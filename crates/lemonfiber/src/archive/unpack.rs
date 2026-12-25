//! Reading an archive back onto disk, safely.
//!
//! Everything about *taking apart* what a capture wrote: where a member is
//! allowed to land, what a leftover staging looks like, how much room a tree
//! needs. Kept apart from the packing side so the rules a hostile archive is held
//! to read as one piece rather than as asides in the middle of writing one.

use std::fs::{self, File};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use lemonfiber_core::archive::Fault;

use lemonfiber_core::copying::Meter;

use super::{Metered, MANIFEST, STAGING};

/// Remove a path whether it is a file, a directory, or a symlink — and treat its
/// absence as already done.
pub(super) fn remove_any(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => Ok(()),
    }
}

/// Unpack every entry into its area's staging directory, refusing any that would
/// escape its area or that is not a plain file or directory.
pub(super) fn stage(
    src: &Path,
    plan: &[(&str, &Path, PathBuf)],
    meter: &dyn Meter,
) -> Result<(), Fault> {
    let file = File::open(src).map_err(fault)?;
    let mut archive = tar::Archive::new(Metered {
        inner: GzDecoder::new(file),
        meter,
    });
    // Force every extracted file to owner-only access. A backup's own permission
    // bits are not trusted: a hostile or tampered archive could store a
    // secret-bearing file — `config/.env` carries the VPN key and provider
    // passwords — group- or world-readable or -writable, defeating the 0600 the
    // rest of the code enforces. The mask clears every group and other bit as each
    // entry is written (the applied mode is `(archive_mode & 0o777) & !0o077`, owner
    // bits only), so nothing lands more open than owner-only whatever the archive
    // claimed; the services reclaim the config permissions they need on the `up` the
    // restore mandates afterwards.
    archive.set_mask(0o077);
    for entry in archive.entries().map_err(fault)? {
        let mut entry = entry.map_err(fault)?;
        let path = entry.path().map_err(fault)?.into_owned();
        if path == Path::new(MANIFEST) {
            continue;
        }
        if !contained(&path) {
            return Err(Fault::refused(
                &path,
                format!(
                    "the archive entry {} would be written outside its area",
                    path.display()
                ),
            ));
        }
        // Drop any leading `./` the archive used, so an entry named `./config/.env`
        // is placed under `config` rather than silently skipped for not beginning
        // with a plain name — the completeness hazard of a partial restore that
        // reports success.
        let normalized: PathBuf = path
            .components()
            .filter(|component| !matches!(component, Component::CurDir))
            .collect();
        let mut components = normalized.components();
        let Some(Component::Normal(_)) = components.next() else {
            // Nothing but `.`: the archive's own root marker, not a member.
            continue;
        };
        let Some((_, _, staging)) = plan
            .iter()
            .find(|(within, _, _)| normalized.starts_with(within))
        else {
            return Err(Fault::refused(
                &normalized,
                format!(
                    "the archive entry {} lies outside every area this restore writes",
                    normalized.display()
                ),
            ));
        };
        match entry.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Directory => {}
            other => {
                return Err(Fault::refused(
                    &normalized,
                    format!(
                        "the archive entry {} is a {other:?}, not a file or directory",
                        normalized.display()
                    ),
                ))
            }
        }

        meter.writing(&normalized.to_string_lossy());
        let rest: PathBuf = components.collect();
        let out = staging.join(&rest);
        if entry.header().entry_type() == tar::EntryType::Directory {
            fs::create_dir_all(&out).map_err(unwritten(&out))?;
        } else {
            // Statement-level rather than `if let`: a joined path always has a
            // parent, so the absent arm would be a line no test could reach.
            out.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .map_err(unwritten(&out))?;
            entry.unpack(&out).map_err(unpacking)?;
        }
    }
    std::io::copy(&mut archive.into_inner(), &mut std::io::sink()).map_err(fault)?;
    Ok(())
}

/// Whether an archive-relative path stays within the tree it unpacks into: a
/// non-empty path of ordinary names, no `..`, no root, no drive prefix.
pub(super) fn contained(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

/// The staging sibling a target area is unpacked into before it is swapped over
/// the target — beside it, so the rename that swaps it stays on one filesystem.
pub(super) fn staging_for(target: &Path) -> PathBuf {
    let name = target.file_name().map_or_else(
        || STAGING.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    target.with_file_name(format!("{name}.{STAGING}"))
}

/// A process-unique temporary name for an archive being written, beside its
/// destination so the rename that places it stays on one filesystem, and carrying
/// the process id so two concurrent captures never write the same temporary.
pub(super) fn write_staging(dest: &Path) -> PathBuf {
    let name = dest.file_name().map_or_else(
        || "backup".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    dest.with_file_name(format!("{name}.{}.{STAGING}", std::process::id()))
}

/// Turn any error carrying a message into an archive [`Fault`].
pub(super) fn fault(error: impl std::fmt::Display) -> Fault {
    Fault::new(error.to_string())
}

/// What turns an error writing `path` on this machine into a [`Fault`] naming it.
pub(super) fn unwritten(path: &Path) -> impl Fn(std::io::Error) -> Fault + '_ {
    move |error| Fault::new(format!("{}: {error}", path.display())).while_writing()
}

/// A fault unpacking one entry: raised reading the archive where its kind is one a
/// stream that cannot be read gives, and raised writing on this machine otherwise.
fn unpacking(error: std::io::Error) -> Fault {
    use std::io::ErrorKind::{InvalidData, InvalidInput, Other, UnexpectedEof};
    let read = matches!(
        error.kind(),
        InvalidData | InvalidInput | Other | UnexpectedEof
    );
    if read {
        fault(error)
    } else {
        fault(error).while_writing()
    }
}

/// Where a commit moves the child of a target at `landed` while it puts the new one in
/// its place.
pub(super) fn aside_of(landed: &Path) -> PathBuf {
    let name = landed
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    landed.with_file_name(format!("{name}.replaced"))
}

/// Refuse to commit `plan` where a child it would replace has an aside a stopped restore
/// left, which may be the only copy of what that child held.
pub(super) fn left_aside(plan: &[(&str, &Path, PathBuf)]) -> Result<(), Fault> {
    for (_, target, staging) in plan {
        let Ok(children) = fs::read_dir(staging) else {
            continue;
        };
        for child in children.flatten() {
            let aside = aside_of(&target.join(child.file_name()));
            if aside.symlink_metadata().is_ok() {
                return Err(Fault::left(
                    &aside,
                    format!(
                        "{} was left by a restore that stopped part-way, and may be the only \
                         copy of what it held",
                        aside.display()
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// The total size of a file, or of everything beneath a directory, apart from what
/// `left_out` names.
///
/// A best-effort estimate for the space check: an entry that cannot be read
/// contributes nothing rather than aborting the measurement, since the headroom
/// the caller keeps absorbs an estimate that is a little low.
pub(super) fn tree_size(path: &Path, left_out: &[PathBuf]) -> u64 {
    if left_out.iter().any(|skipped| skipped == path) {
        return 0;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| tree_size(&entry.path(), left_out))
        .sum()
}

/// The nearest ancestor of `path` that exists, so free space can be read for a
/// backups directory that has not been created yet.
pub(super) fn nearest_existing(path: &Path) -> &Path {
    path.ancestors()
        .find(|ancestor| ancestor.exists())
        .unwrap_or(path)
}

/// Bytes free on the volume `dir` sits on, by the longest mount point that
/// contains it — the same longest-prefix rule the storage check attributes a path
/// to a mount with.
pub(super) fn free_bytes(dir: &Path) -> u64 {
    let probe = nearest_existing(dir).to_path_buf();
    let disks: Vec<sysinfo::Disk> = sysinfo::Disks::new_with_refreshed_list()
        .map(Vec::from)
        .unwrap_or_default();
    disks
        .iter()
        .filter(|disk| probe.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())
        .map_or(0, sysinfo::Disk::available_space)
}
