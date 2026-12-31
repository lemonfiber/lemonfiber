//! Proving a directory can hardlink, in the one place that asks it.
//!
//! The whole media pipeline rests on one property: downloads and the library
//! share a filesystem, so importing a file links it rather than copying it. A
//! filesystem's *type* only hints at whether that works — exFAT never links, a
//! network share usually cannot — so capability is measured, never inferred:
//! create a file, link it, and check the two names point at one underlying file.
//!
//! The [`ports::filesystem`](crate::ports::filesystem) port is deliberately small
//! operations rather than one "test hardlinks" call, because this sequence — the
//! part that decides — belongs above the port where a fake can drive every branch
//! of it without a real disk. Both the storage diagnostic and the setup wizard's
//! data-location step ask the same question, so they ask it through here rather
//! than each keeping a probe of its own to drift.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ports::filesystem::{FileSystem, Identity};

/// What the name of every file the probe creates starts with.
///
/// Unmistakable, so that a probe interrupted mid-run leaves something a person
/// recognises as lemonfiber's rather than a mystery file in their media.
const PROBE: &str = ".lemonfiber-hardlink-probe";

/// How long ago another run made a probe file before it is taken for one that was cut off.
const ABANDONED: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// What a location that cannot hardlink costs, in concrete terms — stated the
/// same way wherever it is reported, at setup and in a later diagnosis, because
/// "hardlinks unsupported" means nothing and this is what it means.
pub const COPY_CONSEQUENCE: &str = "Imports will copy instead of link. Each takes minutes rather \
    than being instant, uses twice the disk while it runs, and torrents cannot seed from the \
    library copy.";

/// What creating and inspecting a hardlink under a directory established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Linked {
    /// The link was made and the two names resolve to one file: it hardlinks,
    /// and this many names point at that file now.
    Yes {
        /// How many names point at the linked file — the evidence the link took.
        links: u64,
    },
    /// The link could not be made: the directory cannot hardlink.
    No,
    /// A probe file could not even be created — the directory is not writable —
    /// carrying the platform's own words for why.
    Unwritable {
        /// The operating system's description of why the file could not be made.
        message: String,
    },
    /// The link was made but could not be confirmed to point at one file: not
    /// disproven, but an unproven guarantee is never reported as met.
    Unconfirmed,
}

/// Create a file under `dir`, link it, and inspect whether the two names are one
/// file — the empirical test, never inferred from the filesystem's name.
///
/// `dir` must be a directory that already exists; a caller testing a location not
/// yet created resolves it to a real ancestor first. Both names are this run's own,
/// so two probes running at once never take each other's files away, and a run
/// interrupted before its cleanup leaves nothing in the way of the next. The probe
/// file is created new, which is refused through a link, because the directory is one
/// containers can write to.
pub(crate) async fn test_link(filesystem: &dyn FileSystem, dir: &Path) -> Linked {
    test_link_into(filesystem, dir, dir).await.0
}

/// The same test from `dir` into `into`: the file is made under the one and its second name
/// under the other. Both must exist already. Answers with it each of the two that is still
/// there after it was removed.
pub(crate) async fn test_link_into(
    filesystem: &dyn FileSystem,
    dir: &Path,
    into: &Path,
) -> (Linked, Vec<PathBuf>) {
    for beneath in [dir, into] {
        swept(beneath);
    }
    let (probe, linked) = names(dir, into);

    if let Err(fault) = filesystem.touch(&probe).await {
        let message = fault.message;
        return (Linked::Unwritable { message }, Vec::new());
    }

    let original = filesystem.identify(&probe).await.ok();
    let made = filesystem.link(&probe, &linked).await;
    let result = if made.is_err() {
        Linked::No
    } else {
        let confirmed = filesystem.identify(&linked).await.ok();
        if same_file(original, confirmed) {
            Linked::Yes {
                links: confirmed.map_or(0, |identity| identity.links),
            }
        } else {
            Linked::Unconfirmed
        }
    };

    let mut left = Vec::new();
    for made in [linked, probe] {
        filesystem.remove(&made).await;
        if filesystem.identify(&made).await.is_ok() {
            left.push(made);
        }
    }
    (result, left)
}

/// Remove each file a probe that was cut off left in `dir`: one named as only a probe names
/// its files, by another run than this one, more than [`ABANDONED`] ago.
fn swept(dir: &Path) {
    let ours = format!("{PROBE}-{}-", std::process::id());
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&format!("{PROBE}-")) || name.starts_with(&ours) {
            continue;
        }
        let left = entry.metadata().ok().filter(std::fs::Metadata::is_file);
        let age = left.and_then(|left| left.modified().ok()?.elapsed().ok());
        if age.is_some_and(|age| age >= ABANDONED) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The probe file's name under `dir` and the second name under `into` it is linked to, both
/// this run's own: named for this process and a count of the probes it has made.
fn names(dir: &Path, into: &Path) -> (PathBuf, PathBuf) {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let name = format!(
        "{PROBE}-{}-{}",
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    );
    (dir.join(&name), into.join(format!("{name}.link")))
}

/// Whether two entries name the same underlying file.
///
/// A zero identity is no identity — a real file's number is never zero, and a
/// platform that reports no file index leaves nothing to compare — so it never
/// counts as a match, however equal two zeroes look.
fn same_file(original: Option<Identity>, confirmed: Option<Identity>) -> bool {
    matches!((original, confirmed), (Some(a), Some(b)) if a.file == b.file && a.file != 0)
}

#[cfg(test)]
mod tests;
