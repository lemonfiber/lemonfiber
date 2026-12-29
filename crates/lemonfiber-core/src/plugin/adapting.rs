//! Who an adapter runs as: the owner of what lemonfiber writes for it, which is the
//! owner of the stack directory, since the key and the configuration an adapter reads
//! are written beneath it and nowhere else.
//!
//! An adapter reads nothing but its own configuration, so it runs as whoever wrote that,
//! whatever `PUID` and `PGID` say; a service that speaks no contract runs as them where
//! the operator set them, and as this same owner otherwise. Root is never the user.
//! Where lemonfiber runs as root, the fallback user is run as instead, and what an adapter
//! reads is that user's.

use std::path::Path;

use crate::project::entry::OPERATOR_FALLBACK;

/// The user and group root is handed over to.
pub(crate) const HANDED_TO: (u32, u32) = (OPERATOR_FALLBACK, OPERATOR_FALLBACK);

/// The user and group an adapter writes its files as and runs as, for an owner of
/// `owner`: the owner itself, or the fallback user where that is root.
#[must_use]
pub(crate) const fn as_adapter(owner: (u32, u32)) -> (u32, u32) {
    if owner.0 == 0 {
        HANDED_TO
    } else {
        owner
    }
}

/// The user and group an adapter of the stack at `stack` runs as, or nothing where the
/// stack directory names no owner.
#[must_use]
pub(crate) fn running_as(stack: &Path) -> Option<(u32, u32)> {
    owner(stack).map(as_adapter)
}

/// `root`, lemonfiber's own throwaway copy of `owner`'s, and everything beneath it given to
/// `to`, no link followed, where `owner` is root.
///
/// # Errors
///
/// As [`handed_over_whole`] refuses.
pub(crate) fn lent_whole(
    root: &Path,
    owner: Option<(u32, u32)>,
    to: (u32, u32),
) -> Result<(), String> {
    let roots = owner.is_some_and(|(uid, _)| uid == 0);
    let given = roots.then(|| handed_over_whole(root, to)).transpose();
    given.map(|_| ())
}

/// `root` and everything beneath it given to `to`, no link followed: a lent adapter's
/// throwaway configuration, where whoever wrote it is not who the adapter runs as.
///
/// # Errors
///
/// Why something beneath it could not be read or handed over.
pub(crate) fn handed_over_whole(root: &Path, to: (u32, u32)) -> Result<(), String> {
    chowned(root, to)?;
    let unread = |why: std::io::Error| format!("{} could not be read: {why}", root.display());
    if !std::fs::symlink_metadata(root).map_err(unread)?.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(root).map_err(unread)? {
        handed_over_whole(&entry.map_err(unread)?.path(), to)?;
    }
    Ok(())
}

/// The user and group owning `path`, read without following a link; nobody where the
/// platform names no owner.
pub(crate) fn owner(path: &Path) -> Option<(u32, u32)> {
    let held = std::fs::symlink_metadata(path).ok()?;
    lemonfiber_platform::fs::owned(&held).map(|owned| (owned.uid, owned.gid))
}

/// `path` given to `to`, without following a link; nothing to hand over where the
/// platform names no owner.
fn chowned(path: &Path, (uid, gid): (u32, u32)) -> Result<(), String> {
    lemonfiber_platform::fs::hand_over(path, uid, gid).map_err(|why| {
        format!(
            "{} could not be handed to {uid}:{gid}: {why}",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests;
