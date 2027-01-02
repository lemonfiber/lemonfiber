//! Whether this copy of lemonfiber runs inside a container, and what that container
//! sees of the machine under it.
//!
//! Compose resolves every bind mount on the machine the engine runs on, never in the
//! container that asked. So a copy of lemonfiber in a container that hands Compose a
//! path it sees has handed over a path the machine may not have, or may have as
//! something else entirely. Two facts settle whether that is so: which container this
//! is, and which machine path stands behind each path it sees.
//!
//! The first is read off the container's own mount table. An engine gives every
//! container its own `/etc/hostname`, bind-mounted from a directory named after the
//! container, so the table names the container in the root of that mount. That holds
//! under Docker, rootless Docker and Podman alike, and on any version of control
//! groups, which is why it is read rather than the hostname — a hostname is
//! whatever the template set — or the control-group file, which says nothing useful
//! once a machine is on the unified hierarchy.
//!
//! The second is asked of the engine, which made the mounts. Both are pure functions
//! here over what was read, so every arrangement is reachable from a test.

use std::path::{Component, Path, PathBuf};

use crate::ports::docker::Mount;

pub use lemonfiber_ports::contained::{MOUNT_TABLE, container};

/// The machine path behind a path this container sees, where a mount accounts for it.
///
/// The deepest mount holding the path wins, because a mount inside another mount
/// hides what was beneath it. Nothing where no mount holds it, which means the path
/// is in the container's own layer and the machine has nothing there at all.
#[must_use]
pub fn behind(mounts: &[Mount], path: &Path) -> Option<PathBuf> {
    mounts
        .iter()
        .filter_map(|mount| {
            let rest = path.strip_prefix(&mount.destination).ok()?;
            Some((depth(&mount.destination), mount.source.join(rest)))
        })
        .max_by_key(|(depth, _)| *depth)
        .map(|(_, host)| host)
}

/// How many directories deep a path is.
fn depth(path: &Path) -> usize {
    path.components()
        .filter(|part| matches!(part, Component::Normal(_)))
        .count()
}

#[cfg(test)]
mod tests;
