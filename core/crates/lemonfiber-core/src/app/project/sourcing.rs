//! Each directory the project on disk mounts from the configuration or mount tree into a
//! service a start starts, made before it as the user lemonfiber runs as where it is not
//! there, and the start refused where a directory of those trees on the way to one is
//! another user's.
//!
//! The engine makes a bind mount's missing source itself, as the user it runs as, and
//! lemonfiber can then make nothing beside it. A source that is there is left as it stands,
//! since the service mounted into it may own it; the directories above it are the stack's.

use std::path::{Path, PathBuf};

use super::super::Ctx;
use super::moving::{change, missing, shown};
use crate::error::codes::life::MOUNT_UNOWNED;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::instant::Instant;
use crate::journal::Kind;
use crate::ports::filesystem::{Lying, Readable};
use crate::stack::Failure;

/// Refuse where a directory beneath `directory` on the way to a source of `mounted` is
/// another user's; and otherwise, except on a rehearsal, make each source of `mounted` not
/// there yet, journalling each directory it makes first.
///
/// # Errors
///
/// [`MOUNT_UNOWNED`], naming the service and the directory; or where the journal cannot be
/// written or a directory cannot be made.
pub(super) fn sourced(
    ctx: &Ctx,
    directory: &Path,
    mounted: &[(String, PathBuf)],
) -> Result<(), Box<Problem>> {
    if let Some((whose, held)) = unowned(ctx, directory, mounted) {
        return Err(Box::new(refused(&whose, &held)));
    }
    let (false, Some(paths)) = (ctx.dry_run, crate::app::targets::layout(ctx)) else {
        return Ok(());
    };
    let confined = ctx.seams.confined.as_ref();
    let stamp = ctx.stamp();
    for (_, source) in mounted {
        if confined.lies(source, directory) != Lying::Absent {
            continue;
        }
        made(ctx, (&paths.journal(), directory), stamp, source)?;
    }
    Ok(())
}

/// Make `source` beneath `directory` as the stack's own, with every directory missing above
/// it, journalling each in `journal` before it is made.
///
/// # Errors
///
/// Where the journal cannot be written, or the directory cannot be made.
pub(super) fn made(
    ctx: &Ctx,
    (journal, directory): (&Path, &Path),
    stamp: Instant,
    source: &Path,
) -> Result<(), Box<Problem>> {
    let changes: Vec<_> = missing(source)
        .into_iter()
        .chain(std::iter::once(source.to_path_buf()))
        .map(|path| change(stamp, Kind::Made { path: shown(&path) }, &path))
        .collect();
    crate::app::recover::journalled(journal, &changes)
        .map_err(|failure| Box::new(failure.problem()))?;
    ctx.seams
        .confined
        .made(source, directory, Readable::Shared)
        .map_err(|fault| {
            Box::new(
                Failure::NotWritten {
                    path: source.to_path_buf(),
                    reason: fault.message,
                }
                .problem(),
            )
        })
}

/// The first directory there beneath `directory` and above a source of `mounted` that is
/// not the writer's own, with the service that source is mounted into.
fn unowned(
    ctx: &Ctx,
    directory: &Path,
    mounted: &[(String, PathBuf)],
) -> Option<(String, PathBuf)> {
    let confined = ctx.seams.confined.as_ref();
    mounted.iter().find_map(|(service, source)| {
        above(directory, source)
            .into_iter()
            .find(|step| {
                confined.lies(step, directory) == Lying::Plain
                    && confined.made(step, directory, Readable::Owner).is_err()
            })
            .map(|step| (service.clone(), step))
    })
}

/// Each directory beneath `directory` and above `source`, nearest `directory` first.
fn above(directory: &Path, source: &Path) -> Vec<PathBuf> {
    let mut steps: Vec<PathBuf> = source
        .ancestors()
        .skip(1)
        .take_while(|step| *step != directory && step.starts_with(directory))
        .map(Path::to_path_buf)
        .collect();
    steps.reverse();
    steps
}

/// The refusal of a start of `whose` beneath `held`, another user's directory.
fn refused(whose: &str, held: &Path) -> Problem {
    let held = held.display();
    Problem::new(
        MOUNT_UNOWNED,
        format!("{whose} was not started: {held} is another user's"),
        format!(
            "{held} is a directory of the stack's own, on the way to one mounted into {whose}, \
             and it belongs to another user, often the one the container engine runs as. \
             lemonfiber could make nothing beside it, so nothing was started."
        ),
        Remedy::new(format!(
            "Hand {held} back to the user lemonfiber runs as, then start again"
        )),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
