//! What a capture is refused with where it has nowhere to go, nothing to hold or no room.

use std::path::PathBuf;

use crate::app::{project, quiesced, Ctx};
use crate::archive::{Fault, Space};
use crate::backup::Scope;
use crate::error::codes::backup::{
    NOTHING_TO_KEEP, NOT_MEASURED, NOT_WRITTEN, NOWHERE_TO_KEEP, NO_ROOM, STILL_RUNNING,
};
use crate::error::{Code, Problem, Remedy, State};
use crate::project::entry::{services_config_dir, services_mount_dir};

use super::BACKUP;

/// The refusals of a capture that a client branches on.
pub const REFUSALS: [Code; 1] = [NOTHING_TO_KEEP];

/// The refusal for a run that cannot say where its own files go.
///
/// Resolving the configuration home is the surface's half of this, and a machine
/// that will not answer leaves no backups directory to name. Refused rather than
/// written to a guessed path: a backup nobody can find again is not a backup.
pub(super) fn nowhere_to_keep() -> Problem {
    Problem::new(
        NOWHERE_TO_KEEP,
        "This run has nowhere it knows to keep a backup",
        "An archive is written into lemonfiber's own directory, and this machine would not say \
         where that is. Nothing was written.",
        Remedy::new("Set a home directory for this user and run it again"),
    )
    .in_state(State::Guided)
}

/// The refusal where the engine does not answer, saying where the services' own directories
/// are, so they can be copied by hand.
pub(super) fn unproven(ctx: &Ctx) -> Problem {
    let refused = quiesced::unproven(STILL_RUNNING, BACKUP);
    let named = |refused: Problem, project: PathBuf| {
        refused.with_detail(format!(
            "The services' own files are in {} and {}",
            services_config_dir(&project).display(),
            services_mount_dir(&project).display()
        ))
    };
    project::directory(ctx).into_iter().fold(refused, named)
}

/// The refusal for a capture that found no file to copy.
pub(super) fn nothing_to_keep(scope: &Scope) -> Problem {
    let (summary, remedy) = match scope {
        Scope::Service { name } => (
            format!("There is nothing of {name} here to back up"),
            "Name a service this stack runs, and start it once so it writes its configuration",
        ),
        Scope::WholeStack | Scope::Existing { .. } => (
            "There is nothing here to back up".to_owned(),
            "Set lemonfiber up and start the stack once, then try again",
        ),
    };
    Problem::new(
        NOTHING_TO_KEEP,
        summary,
        "No file was found where its configuration is kept, so a backup would have held \
         nothing. Nothing was written.",
        Remedy::new(remedy),
    )
    .in_state(State::Guided)
}

/// The problem for a capture that will not fit the disk.
pub(super) fn no_room(space: Space) -> Problem {
    Problem::new(
        NO_ROOM,
        "There is not enough room for a backup",
        "A backup is written to the same disk it protects, and this one would not fit with room to spare. Nothing was captured.",
        Remedy::new("Free some space on the backups volume, or lower how many backups are kept"),
    )
    .with_detail(format!(
        "needs about {} bytes, {} free",
        space.needed, space.available
    ))
}

/// The problem for an archive that could not be written.
pub(super) fn not_written(fault: &Fault) -> Problem {
    Problem::new(
        NOT_WRITTEN,
        "The backup could not be written",
        "The capture was stopped part-way. A configuration backup is what makes the rest recoverable, so this is worth fixing before a risky change.",
        Remedy::new("Check the backups volume is writable and try again"),
    )
    .with_detail(fault.message.clone())
}

/// The problem for a capture whose room could not be measured.
pub(super) fn not_measured(fault: &Fault) -> Problem {
    Problem::new(
        NOT_MEASURED,
        "The room for a backup could not be measured",
        "lemonfiber checks a backup will fit before it starts one, and could not read the space this time. Nothing was captured.",
        Remedy::new("Check the backups location is reachable and try again"),
    )
    .in_state(State::Guided)
    .with_detail(fault.message.clone())
}
