//! A walk from a root to what a throwaway copy reads or a container is handed, through no
//! link: every file beneath a directory, read through the handle opened to it, and a
//! directory refused where a link or anything but a directory stands on the way.

use std::path::{Path, PathBuf};

use lemonfiber_platform::fs;
use lemonfiber_plugin::standing_in::beneath;

/// Whether a directory is there, reached from a root through no link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reached {
    /// It is there, every step to it a directory of its own.
    There,
    /// A step to it is not there.
    Absent,
}

/// Every file beneath `top`, with its path beneath it, sorted; none where `top` is not
/// there, and refused where a link stands anywhere from `root` down, where anything is
/// neither a file nor a directory, or where they pass `bounds`, files and bytes in all,
/// naming them as `what`.
pub(crate) fn tree(
    root: &Path,
    top: &Path,
    bounds: (usize, u64),
    what: &str,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let (most_files, most_bytes) = bounds;
    let mut found = Vec::new();
    if linkless(root, top, &STARTING)? == Reached::Absent {
        return Ok(found);
    }
    let mut weight = 0_u64;
    let mut waiting = vec![top.to_path_buf()];
    while let Some(dir) = waiting.pop() {
        for (at, kind) in listed(&dir).map_err(|why| unread(&dir, &why))? {
            let named = at.strip_prefix(top).unwrap_or(&at).display().to_string();
            if kind.is_dir() {
                waiting.push(at);
                continue;
            }
            if !kind.is_file() {
                return Err(unkind(&named));
            }
            let bytes = read(
                &at,
                top,
                &named,
                most_bytes.saturating_sub(weight),
                &STARTING,
            )?;
            weight = weight.saturating_add(bytes.len() as u64);
            found.push((named, bytes));
            if found.len() > most_files || weight > most_bytes {
                return Err(format!(
                    "{what} pass {most_files} files or {most_bytes} bytes"
                ));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Every entry of `dir`, with what it is at its own name, never through a link.
fn listed(dir: &Path) -> std::io::Result<Vec<(PathBuf, std::fs::Metadata)>> {
    std::fs::read_dir(dir).and_then(|entries| {
        entries
            .map(|entry| {
                entry.and_then(|entry| {
                    let at = entry.path();
                    std::fs::symlink_metadata(&at).map(|kind| (at, kind))
                })
            })
            .collect()
    })
}

/// Refuse where a directory or a file a container is handed does not lie where throwaway
/// copies are made, is reached from there through a link, or is itself a link or a device.
pub(crate) fn unlinked<'a>(sources: impl IntoIterator<Item = &'a Path>) -> Result<(), String> {
    sources.into_iter().try_for_each(handed)
}

/// Refuse `source` as [`unlinked`] refuses one of its sources.
fn handed(source: &Path) -> Result<(), String> {
    let temp = std::env::temp_dir();
    if !source.starts_with(&temp) {
        return Err(format!(
            "{} does not lie where lemonfiber makes its throwaway copies, so no container was \
             started",
            source.display()
        ));
    }
    let above = source
        .parent()
        .filter(|above| above.starts_with(&temp))
        .unwrap_or(source);
    if linkless(&temp, above, &MOUNTED)? == Reached::Absent {
        return Ok(());
    }
    match std::fs::symlink_metadata(source) {
        Ok(kind) if kind.is_dir() || kind.is_file() => Ok(()),
        Ok(_) => Err(unmounted(&source.display().to_string())),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(why) => Err(unlooked(source, &why)),
    }
}

/// Whether the directory `top` is there, every step to it from `root` a directory of its
/// own; refused in `refusals`' words where one is a link or anything else.
pub(super) fn linkless(root: &Path, top: &Path, refusals: &Refusals) -> Result<Reached, String> {
    let mut here = root.to_path_buf();
    for step in top.strip_prefix(root).unwrap_or(top).components() {
        here.push(step);
        match std::fs::symlink_metadata(&here) {
            Ok(kind) if kind.is_dir() => {}
            Ok(_) => return Err((refusals.unkind)(&here.display().to_string())),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Reached::Absent),
            Err(why) => return Err((refusals.unread)(&here, &why)),
        }
    }
    Ok(Reached::There)
}

/// The refusal of something in the starting files that is not a file or a directory.
pub(super) fn unkind(named: &str) -> String {
    format!("{named} is a link or a device, and no starting file may be either")
}

/// The refusal of a container handed a directory reached through something that is not a
/// directory.
fn unmounted(named: &str) -> String {
    format!("{named} is a link or a device, so no container was started")
}

/// The refusal of a container handed a directory that could not be looked at.
fn unlooked(at: &Path, why: &std::io::Error) -> String {
    format!(
        "{} could not be looked at, so no container was started: {why}",
        at.display()
    )
}

/// What a walk from a root says where a step is not a directory or cannot be looked at.
pub(super) struct Refusals {
    /// Where a step is a link or anything else but a directory.
    pub(super) unkind: fn(&str) -> String,
    /// Where a step cannot be looked at.
    pub(super) unread: fn(&Path, &std::io::Error) -> String,
}

/// A walk through the starting files.
pub(super) const STARTING: Refusals = Refusals { unkind, unread };

/// A walk to a file a service is started over in its recordings alone.
const RECORDED: Refusals = Refusals {
    unkind: |named| format!("{named} is a link or a device, and no recorded file may be either"),
    unread: |at, why| {
        format!(
            "the recorded file could not be read at {}: {why}",
            at.display()
        )
    },
};

/// A walk to a directory a container is handed.
const MOUNTED: Refusals = Refusals {
    unkind: unmounted,
    unread: unlooked,
};

/// One file, opened through no link at its name and never waited on, held by the handle
/// that was opened to being a file, the one its name resolves to beneath `top`, and
/// read to at most one byte past `room`; refused in `refusals`' words.
pub(super) fn read(
    at: &Path,
    top: &Path,
    named: &str,
    room: u64,
    refusals: &Refusals,
) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let read = unfollowed(at).and_then(|file| {
        let kinds = file.metadata().and_then(|kind| {
            std::fs::canonicalize(top).and_then(|inside| {
                std::fs::canonicalize(at).map(|resolved| {
                    kind.is_file()
                        && resolved.starts_with(inside)
                        && fs::same_file(&file, &resolved)
                })
            })
        });
        kinds.and_then(|plain| {
            let mut bytes = Vec::new();
            if plain {
                file.take(room.saturating_add(1))
                    .read_to_end(&mut bytes)
                    .map(|_| bytes)
            } else {
                Err(std::io::ErrorKind::InvalidInput.into())
            }
        })
    });
    read.map_err(|why| {
        if why.kind() == std::io::ErrorKind::InvalidInput {
            (refusals.unkind)(named)
        } else {
            (refusals.unread)(at, &why)
        }
    })
}

/// The bytes of `file` beneath the plugin's source at `root`, to be laid at `path` beneath a
/// service's configuration directory, read to at most one byte past `most`; refused where
/// either is not a path beneath where it starts, or where the file is not there, is reached
/// through a link or is not a plain file.
pub(crate) fn sourced(root: &Path, file: &str, path: &str, most: u64) -> Result<Vec<u8>, String> {
    if !beneath(path) || !beneath(file) {
        return Err(format!(
            "{file} laid at {path} is not a file beneath the plugin's source laid at a \
             path beneath the configuration directory"
        ));
    }
    let at = root.join(file);
    let absent = format!("{file} is not there, so nothing is laid at {path}");
    if linkless(root, at.parent().unwrap_or(root), &RECORDED)? == Reached::Absent {
        return Err(absent);
    }
    match std::fs::symlink_metadata(&at) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Err(absent),
        Err(why) => return Err((RECORDED.unread)(&at, &why)),
        Ok(kind) if !kind.is_file() => return Err((RECORDED.unkind)(file)),
        Ok(_) => {}
    }
    read(&at, root, file, most, &RECORDED)
}

/// `at`, opened for reading, refusing a link at its name and refusing to wait where the
/// platform has flags for either.
fn unfollowed(at: &Path) -> std::io::Result<std::fs::File> {
    fs::unfollowed_unwaiting(std::fs::File::options().read(true)).open(at)
}

/// Why the starting files could not be read.
pub(super) fn unread(at: &Path, why: &std::io::Error) -> String {
    format!(
        "the starting files could not be read at {}: {why}",
        at.display()
    )
}
