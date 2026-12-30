//! Writing the embedded stack to disk without clobbering an operator's edits.
//!
//! The stack lemonfiber ships is written out so Compose can read it, on every
//! invocation rather than cached, so an upgrade never leaves a stale copy behind.
//! Those files are the operator's to edit, though, so a blind re-write would lose a
//! change they made by hand on the next run. This writes each file only where it is
//! safe to — absent, or still holding what lemonfiber last wrote — and leaves a file
//! the operator has changed exactly as it is, reporting it with a diff rather than
//! overwriting it. An external stack is theirs entirely and is left untouched.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::app::targets::held_beneath;
use crate::materialised::{checksum, decide, diff, Decision, Materialised, Seen};
use crate::model::StackEdit;
use crate::ports::filesystem::{Confined, Readable};
use crate::stack::{Failure, Source};

/// Write the stack under `into`, preserving any file the operator has edited, and
/// return where it lives and which files were left as they set them.
///
/// An external stack is already on disk and is returned as it is. An embedded stack
/// is written file by file: each is compared, by content, against what lemonfiber
/// last wrote (read from `record_path`) so an operator's edit is told from a version
/// not yet upgraded — the edit is preserved and reported, the rest written. The
/// record of what was written is updated for the next run.
///
/// # Errors
///
/// Returns [`Failure`] when there is nowhere to write an embedded stack to, or when
/// a file cannot be written.
pub(crate) fn materialise(
    confined: &dyn Confined,
    source: Source,
    into: Option<&Path>,
    record_path: Option<&Path>,
    unmanaged: &[(String, String)],
) -> Result<(PathBuf, Vec<StackEdit>), Failure> {
    write_stack(
        confined,
        source,
        into,
        record_path,
        unmanaged,
        Pass::Materialise,
    )
    .map(|(at, reverting)| (at, reverting.edits))
}

/// Overwrite the stack back to lemonfiber's own version, reverting every file the
/// operator had edited — the write side of a full reset. Returns, as [`StackEdit`]s, the
/// edits that were reverted (the diff of what was lost). A
/// reset is the explicit consent to let lemonfiber's state win, so the record is brought
/// to what was written and the reverted file is no longer read as drift. Each file it wrote
/// that was no edit of theirs, missing or behind what lemonfiber ships, is named beside them.
///
/// # Errors
///
/// Returns [`Failure`] when there is nowhere to write to, or a file cannot be written.
pub(crate) fn reset_stack(
    confined: &dyn Confined,
    source: Source,
    into: Option<&Path>,
    record_path: Option<&Path>,
    unmanaged: &[(String, String)],
) -> Result<Reverting, Failure> {
    write_stack(confined, source, into, record_path, unmanaged, Pass::Reset)
        .map(|(_, reverting)| reverting)
}

/// What a reset does to the stack's files, or would.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Reverting {
    /// The operator's edits it reverts.
    pub(crate) edits: Vec<StackEdit>,
    /// Each file it writes that is no edit of theirs: missing, or behind what lemonfiber ships.
    pub(crate) writes: Vec<PathBuf>,
}

/// Where the stack would live and which files the operator has edited, without
/// writing a byte of it — the materialise a rehearsal does.
///
/// The same walk over the same files, with the writing left out. That is the whole of
/// the difference, and it is why this is a `Pass` rather than a second function: the
/// edits a rehearsal reports are found by the comparison an ordinary run makes on its
/// way to writing, so a preview computed some other way would be a second account of
/// what is on disk and the two would drift.
///
/// # Errors
///
/// Returns [`Failure`] where there is nowhere the stack could live to read from.
pub(crate) fn would_materialise(
    confined: &dyn Confined,
    source: Source,
    into: Option<&Path>,
    record_path: Option<&Path>,
    unmanaged: &[(String, String)],
) -> Result<(PathBuf, Vec<StackEdit>), Failure> {
    write_stack(
        confined,
        source,
        into,
        record_path,
        unmanaged,
        Pass::Preview,
    )
    .map(|(at, reverting)| (at, reverting.edits))
}

/// The edits a reset would revert, without touching a thing — the operator's hand-edited
/// stack files, each with the diff of what would be lost, and each other file it would write.
/// The preview a reset shows before it is confirmed.
///
/// # Errors
///
/// Returns [`Failure`] only where there is nowhere the stack could live to read from.
pub(crate) fn pending_reverts(
    confined: &dyn Confined,
    source: Source,
    into: Option<&Path>,
    record_path: Option<&Path>,
    unmanaged: &[(String, String)],
) -> Result<Reverting, Failure> {
    write_stack(
        confined,
        source,
        into,
        record_path,
        unmanaged,
        Pass::Preview,
    )
    .map(|(_, reverting)| reverting)
}

/// Which pass over the stack this is: an ordinary materialise (write lemonfiber's, keep
/// the operator's edits), a reset (write lemonfiber's over the operator's edits too), or a
/// preview (touch nothing, only report what a reset would revert).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Materialise,
    Reset,
    Preview,
}

/// The one walk behind materialise, reset and its preview: decide each file three ways,
/// and act per `pass` — writing lemonfiber's version, preserving or reverting an edit, or
/// only collecting what a reset would revert. An operator's edit is always returned with
/// its diff; the pass decides whether it was preserved, reverted, or merely previewed.
fn write_stack(
    confined: &dyn Confined,
    source: Source,
    into: Option<&Path>,
    record_path: Option<&Path>,
    unmanaged: &[(String, String)],
    pass: Pass,
) -> Result<(PathBuf, Reverting), Failure> {
    let files = source.files();
    if files.is_empty() {
        // External, or nothing to write: left exactly as it is.
        return source
            .materialise(into)
            .map(|path| (path, Reverting::default()));
    }
    let Some(into) = into else {
        return Err(Failure::NowhereToWrite);
    };

    let writing = pass != Pass::Preview;
    let mut record = load(record_path);
    let (mut edits, mut writes) = (Vec::new(), Vec::new());
    for (relative, content) in files {
        let key = relative.to_string_lossy();
        // An area the operator declared unmanaged, skipped on every pass — including a
        // reset, which is otherwise the consent to let lemonfiber's state win. Two
        // explicit decisions, and the one that says "never write here" is the one that
        // has to hold, because the other failing quietly is how somebody comes to
        // believe a file is theirs while a command they ran reverts it.
        //
        // Skipped before the comparison rather than after it, so the record of what
        // lemonfiber wrote gains no entry for a file lemonfiber is not writing. An
        // entry there would read, on the first run after a declaration is taken back,
        // as lemonfiber's own file to overwrite.
        if crate::unmanaged::covers(unmanaged, &key) {
            continue;
        }
        let content = Cow::Borrowed(content);
        let target = into.join(&relative);
        // A file that stands exactly as lemonfiber last left it, made from the same
        // shipped content, is current without being read or checksummed again — which
        // is most of them on most runs.
        let from = checksum(&content);
        if record.unchanged(&key, Seen::of(&target, from, false)) {
            continue;
        }
        let within = held_beneath(into, &relative);
        let on_disk = on_disk(confined, &target, &within);
        let content = carrying_regions(content, on_disk.as_deref());
        let desired = checksum(&content);
        let actual = on_disk.as_deref().map(checksum);
        let regions = crate::region::holds(&content);
        let decision = decide(record.checksum(&key), actual, desired);
        if decision == Decision::Write {
            writes.push(target.clone());
        }
        match decision {
            Decision::Write if writing => {
                write(confined, (&target, &within), &content)?;
                record.record(&key, desired);
                record.saw(&key, Seen::of(&target, from, regions));
            }
            // Already what lemonfiber would write: recorded so the next run reads it as
            // lemonfiber's own rather than the operator's.
            Decision::Fresh if writing => {
                record.record(&key, desired);
                record.saw(&key, Seen::of(&target, from, regions));
            }
            // A preview touches nothing and records nothing.
            Decision::Write | Decision::Fresh => {}
            // The operator's edit. An ordinary materialise leaves it, its record kept at
            // what lemonfiber last wrote so it goes on being recognised; a reset writes
            // lemonfiber's version over it and records that; a preview does neither.
            // Either way it is returned with a diff — held back, reverted, or previewed.
            Decision::Preserve => {
                let yours = on_disk.unwrap_or_default();
                if pass == Pass::Reset {
                    write(confined, (&target, &within), &content)?;
                    record.record(&key, desired);
                    record.saw(&key, Seen::of(&target, from, regions));
                }
                edits.push(StackEdit {
                    path: key.into_owned(),
                    diff: diff(
                        &String::from_utf8_lossy(&yours),
                        &String::from_utf8_lossy(&content),
                    ),
                });
            }
        }
    }
    if writing {
        save(record_path, &record);
    }
    Ok((into.to_path_buf(), Reverting { edits, writes }))
}

/// What lemonfiber intends for a stack file, with every region written into it since
/// carried over from the copy on disk.
///
/// A region is lemonfiber's own writing — a plugin's route through the proxy, its entry
/// on the dashboard — so what lemonfiber intends for the file is the shipped content
/// and the regions both. Intending the shipped content alone would read the file as
/// out of date and write the shipped copy over the regions, taking a plugin off the
/// proxy while it is still installed. The same on every pass: a reset puts back what
/// the operator changed and keeps what lemonfiber wrote, and a preview says so.
fn carrying_regions<'a>(content: Cow<'a, [u8]>, on_disk: Option<&[u8]>) -> Cow<'a, [u8]> {
    let carried = match (
        on_disk.map(String::from_utf8_lossy),
        std::str::from_utf8(&content),
    ) {
        (Some(disk), Ok(desired)) => {
            Some(crate::region::carried(&disk, desired)).filter(|carried| carried != desired)
        }
        _ => None,
    };
    carried.map_or(content, |carried| Cow::Owned(carried.into_bytes()))
}

/// What a stack file holds on disk, read never through a link: nothing where it is not
/// there, or where something other than a plain file of its directory's own is, which the
/// write that follows then refuses by name.
fn on_disk(confined: &dyn Confined, target: &Path, within: &Path) -> Option<Vec<u8>> {
    crate::within::read_unlinked(confined, target, within)
        .ok()
        .flatten()
        .map(String::into_bytes)
}

/// Read the record of what lemonfiber last wrote, or an empty one where none is
/// kept. A record that cannot be read leaves an empty one, under which a file that
/// differs is preserved rather than overwritten — the safe direction when what was
/// written cannot be recalled.
fn load(record_path: Option<&Path>) -> Materialised {
    super::record::kept(record_path)
}

/// Write the record where the next run will read it. Best-effort, like the stack it
/// describes: a run that cannot persist it still wrote the stack, and the worst a
/// lost record costs is the next run preserving a file it could have safely rewritten.
fn save(record_path: Option<&Path>, record: &Materialised) {
    let _ = super::record::keep(record_path, record);
}

/// Write one stack file, making its parent directory first. Both ways it can fail —
/// the directory or the file — funnel through one place that names the file, so
/// there is a single wording of the failure rather than one per step.
fn write(
    confined: &dyn Confined,
    (target, within): (&Path, &Path),
    content: &[u8],
) -> Result<(), Failure> {
    write_file(confined, (target, within), content).map_err(|error| Failure::NotWritten {
        path: target.to_path_buf(),
        reason: error.to_string(),
    })
}

/// The filesystem writes themselves: the parent directory, then the file, held beneath
/// `within`. The parent is made with a statement-level `?` rather than one inside an
/// `if`, which a coverage pass reads as a branch that the always-present parent never
/// leaves.
fn write_file(
    confined: &dyn Confined,
    (target, within): (&Path, &Path),
    content: &[u8],
) -> std::io::Result<()> {
    target.parent().map_or(Ok(()), |parent| {
        confined
            .made(parent, within, Readable::Shared)
            .map_err(|fault| std::io::Error::other(fault.message))
    })?;
    crate::within::write_unlinked(confined, target, within, content)
}

#[cfg(test)]
mod tests;
