//! A start refused where a directory the project on disk mounts into a service is reached
//! through a link beneath the project directory, which the engine would follow, and each
//! such directory made first where it is not there and given to the user its service runs as
//! where it is root's.

use std::path::{Path, PathBuf};

use super::super::Ctx;
use crate::error::codes::life::MOUNT_LINKED;
use crate::error::{Problem, Remedy, State};
use crate::ports::filesystem::{Beneath, Lying};
use crate::project::document::{sources, started_with};
use crate::project::FILE;

/// Refuse where the project on disk, or a directory it mounts into any of its services, is
/// reached through a link beneath the project directory; and otherwise make each such
/// directory of a service a start of `addressed` starts that is not there yet, as
/// [`super::sourcing::sourced`] does, and give each to the user its service runs as, as
/// [`super::giving::given`] does.
///
/// # Errors
///
/// [`MOUNT_LINKED`], naming each service and path reached through a link; and what
/// [`super::sourcing::sourced`] and [`super::giving::given`] refuse.
pub(crate) fn unlinked(ctx: &Ctx, addressed: &[String]) -> Result<(), Box<Problem>> {
    let Some(directory) = super::directory(ctx) else {
        return Ok(());
    };
    let confined = ctx.seams.confined.as_ref();
    let project = directory.join(FILE);
    let (mounted, started, text): (Vec<(String, PathBuf)>, _, _) =
        match confined.read(&project, &directory) {
            Beneath::Read(text) => (
                sources(&text)
                    .into_iter()
                    .map(|(service, source)| {
                        let beneath = source.strip_prefix("./").unwrap_or(&source);
                        (service, directory.join(beneath))
                    })
                    .collect(),
                started_with(&text, addressed),
                text,
            ),
            Beneath::Absent => (Vec::new(), std::collections::BTreeSet::new(), String::new()),
            Beneath::Escaped => {
                let linked = [(STACK.to_owned(), project.clone())];
                return Err(Box::new(refused(STACK, &project, &linked)));
            }
        };
    let linked: Vec<(String, PathBuf)> = mounted
        .iter()
        .filter(|(_, path)| confined.lies(path, &directory) == Lying::Escaped)
        .cloned()
        .collect();
    match linked.as_slice() {
        [] => {
            let starting: Vec<(String, PathBuf)> = mounted
                .into_iter()
                .filter(|(service, _)| started.contains(service))
                .collect();
            super::sourcing::sourced(ctx, &directory, &starting)?;
            let sources: Vec<PathBuf> = starting.into_iter().map(|(_, source)| source).collect();
            super::giving::given(ctx, (&directory, &text), &sources, None)
        }
        [(whose, path), ..] => Err(Box::new(refused(whose, path, &linked))),
    }
}

/// Who a start over a project reached through a link is refused for.
const STACK: &str = "the stack";

/// The refusal of a start of `whose` over `path`, with each of `linked` beside it.
fn refused(whose: &str, path: &Path, linked: &[(String, PathBuf)]) -> Problem {
    let path = path.display();
    Problem::new(
        MOUNT_LINKED,
        format!("{whose} was not started: {path} is reached through a link"),
        format!(
            "The engine follows a link wherever it mounts, so {whose} would be handed whatever \
             {path} points at on this machine. A stack lemonfiber wrote has no link there, so \
             nothing was started."
        ),
        Remedy::new(format!("Take the link away at {path}, then start again")),
    )
    .in_state(State::Guided)
    .with_detail(
        linked
            .iter()
            .map(|(whose, path)| format!("{whose}: {}", path.display()))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[cfg(test)]
mod tests;
