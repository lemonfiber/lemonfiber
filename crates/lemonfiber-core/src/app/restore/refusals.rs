//! What a restore says when it will not happen, and the way out it names.
//!
//! Apart from the flow above because the flow is about the archive and these are about
//! the operator: which refusal they are handed, the words they read it in, and what they
//! can do next. Together so that the one property holding across all of them stays
//! visible — every refusal says whether anything was touched, because an operator told
//! only that a restore failed has no way to tell whether the configuration they were
//! restoring over is still there.
//!
//! Each code is declared beside the refusal that raises it. There is no registry of codes
//! to keep in step, so the declaration and the words an operator reads are one thing.

use std::path::Path;

use crate::archive::Fault;
use crate::backup::Relocation;
use crate::error::codes::config::CONFIG_NOT_WRITTEN;
use crate::error::codes::restore::{
    CLAIM_UNFORGOTTEN, CORRUPT, GUARD_LINKED, INCOMPATIBLE, NEEDS_REPOINT, NOT_KEPT_HERE, NOT_OURS,
    NOT_REPOINTED, NOT_RESTORED, NOWHERE_KEPT, TOO_NEW, UNSAFE,
};
use crate::error::{Problem, Remedy, State};

/// The refusal for a run that cannot say where its own files go.
pub(crate) fn nowhere() -> Problem {
    Problem::new(
        NOWHERE_KEPT,
        "This run has nowhere it knows to look for a backup",
        "Backups are kept in lemonfiber's own directory, and this machine would not say where \
         that is. Nothing was touched.",
        Remedy::new("Set a home directory for this user and run it again"),
    )
    .in_state(State::Guided)
}

/// The refusal for a name that is not one of the backups kept here.
///
/// The name is quoted back because the caller chose it and a caller that mistyped
/// one needs to see which. What it is not is followed: a name carrying a path is a
/// request to read somewhere lemonfiber does not keep archives, and the server runs
/// as the operator.
pub(crate) fn not_kept_here(name: &str) -> Problem {
    Problem::new(
        NOT_KEPT_HERE,
        format!("{name} is not one of the backups kept here"),
        "A restore asked for by name restores one of the archives this machine took, which are \
         files in one directory. A name holding a path, or climbing out of that directory, is \
         refused rather than followed. Nothing was touched.",
        Remedy::new("Ask for one of the backups by the name it was written under"),
    )
    .in_state(State::Guided)
}

/// The refusal for settings that landed but could not be pointed at this machine.
///
/// Its own refusal rather than the store's, because what failed is the last step of
/// a restore that has already replaced the files: the archive is in place and its
/// recorded data root is the one it was taken against, which is not here.
pub(crate) fn not_repointed(cause: &Problem) -> Problem {
    Problem::new(
        NOT_REPOINTED,
        "The restored settings still name the backup's own data root",
        "The archive was unpacked, and the data root it recorded could not be changed to this \
         machine's — so the restored settings point at a library that is not here.",
        Remedy::new("Set the data root by hand, then run a seed"),
    )
    .in_state(State::Guided)
    .caused_by(cause.clone())
}

/// The refusal for a restore that could not leave the stream guard `guard` holding nothing, since
/// the directory `at` on the way to what it enforces is a link.
pub(crate) fn linked(guard: &str, at: &Path) -> Problem {
    Problem::new(
        GUARD_LINKED,
        format!("The backup was not restored: {} is a link", at.display()),
        format!(
            "{guard} keeps what it enforces beneath it, and a restore takes that away so that \
             {guard} lets nobody in on an older list. A link there is not followed. Nothing was \
             touched."
        ),
        Remedy::new("Put a directory in the place of the link, then restore again"),
    )
    .in_state(State::Guided)
}

/// The refusal for a restore whose record of who holds the services it puts back could not
/// be updated.
pub(crate) fn unforgotten(cause: &Problem) -> Problem {
    Problem::new(
        CLAIM_UNFORGOTTEN,
        "The backup was not restored: lemonfiber could not update its record of who holds the \
         services it puts back",
        "The restored state may be from before lemonfiber claimed a service, and a record that \
         outlived it would keep that service running on a claim it never made. Nothing was \
         touched.",
        Remedy::new(
            "Check baseline.json in lemonfiber's configuration directory can be written, then \
             restore again",
        ),
    )
    .in_state(State::Guided)
    .caused_by(cause.clone())
}

/// The refusal for a restore stopped before it moved anything, whose record of who holds
/// the services it would have put back could not be written back as it was.
pub(crate) fn unrestored(cause: &Problem) -> Problem {
    Problem::new(
        CLAIM_UNFORGOTTEN,
        "The backup was not restored, and lemonfiber could not put back its record of who \
         holds the services it would have restored",
        "The restore stopped before it moved anything, after it had forgotten that lemonfiber \
         holds those services. Writing the record back as it was failed, so the next start \
         asks each one's adapter who holds it.",
        Remedy::new(
            "Check baseline.json in lemonfiber's configuration directory can be written, then \
             restore again",
        ),
    )
    .in_state(State::Guided)
    .caused_by(cause.clone())
}

/// The refusal for a restore that would commit over what a restore that stopped part-way
/// left, as `fault` names it.
pub(crate) fn left_behind(fault: &Fault) -> Problem {
    Problem::new(
        CONFIG_NOT_WRITTEN,
        "The backup was not restored: a restore that was stopped earlier left something where \
         this one would write",
        "A restore moves what it replaces aside before it puts the new copy in place, and one \
         that stopped part-way left that aside behind. It may be the only copy of what it held, \
         so nothing was moved and the configuration is as it was.",
        Remedy::new("Move what is named below somewhere safe, then restore again"),
    )
    .in_state(State::Guided)
    .with_detail(fault.left.clone().unwrap_or_default())
}

/// The refusal for a restore that could not write where it restores to, as `fault` says,
/// before it moved anything.
pub(crate) fn unstaged(fault: &Fault) -> Problem {
    Problem::new(
        CONFIG_NOT_WRITTEN,
        "The backup was not restored: this machine could not write where it restores to",
        "A restore unpacks a backup beside what it replaces before it moves anything, and \
         writing there failed, so nothing was moved and the configuration is as it was. The \
         backup itself is not at fault.",
        Remedy::new(
            "Check the location named below can be written and has room, then restore again",
        ),
    )
    .in_state(State::Guided)
    .with_detail(fault.message.clone())
}

/// The refusal for a restore whose record of who holds the services it puts back is there
/// but could not be read.
pub(crate) fn unread() -> Problem {
    Problem::new(
        CLAIM_UNFORGOTTEN,
        "The backup was not restored: lemonfiber could not read its record of who holds the \
         services it puts back",
        "The restored state may be from before lemonfiber claimed a service, and a record that \
         outlived it would keep that service running on a claim it never made. Nothing was \
         touched.",
        Remedy::new(
            "Check baseline.json in lemonfiber's configuration directory can be read, then \
             restore again",
        ),
    )
    .in_state(State::Guided)
}

/// The problem for an archive that cannot be read at all.
pub(crate) fn corrupt(fault: &Fault) -> Problem {
    Problem::new(
        CORRUPT,
        "The backup could not be read",
        "A restore verifies the archive before it changes anything, and this one could not be read — most often it is truncated or not a lemonfiber backup. Nothing was touched.",
        Remedy::new("Check the archive, or restore from a different backup"),
    )
    .in_state(State::Guided)
    .with_detail(fault.message.clone())
}

/// The problem for an archive from a newer lemonfiber.
pub(crate) fn too_new(archive: &str, current: &str) -> Problem {
    Problem::new(
        TOO_NEW,
        "This backup is from a newer lemonfiber",
        "It may hold configuration this version would not restore correctly, so it is refused rather than half-applied. Nothing was touched.",
        Remedy::new("Update lemonfiber to at least the version that made the backup, then restore"),
    )
    .in_state(State::Guided)
    .with_detail(format!("the backup is {archive}, this is {current}"))
}

/// The problem for an archive in a format this build cannot restore.
pub(crate) fn incompatible(detail: &str) -> Problem {
    Problem::new(
        INCOMPATIBLE,
        "This backup is not in a format this lemonfiber can restore",
        "Restoring it could leave the configuration in a state neither version expects, so it is refused. Nothing was touched.",
        Remedy::new(
            "Restore it with the lemonfiber version that made it, or take its files out by hand \
             with tar -xzf",
        ),
    )
    .in_state(State::Guided)
    .with_detail(detail.to_owned())
}

/// The refusal for an archive of a setup lemonfiber does not manage.
///
/// Deliberately not a failure of the archive: it is a good capture of exactly what
/// it says it holds, and the operator may well want it back. What lemonfiber will
/// not do is write it back for them. Every other refusal here protects the archive
/// from this machine; this one protects a tree on this machine that was never
/// lemonfiber's to write to, so the remedy hands the work over rather than
/// suggesting another way to ask.
pub(crate) fn not_ours(project: &str, paths: &[String]) -> Problem {
    Problem::new(
        NOT_OURS,
        "This backup holds a setup lemonfiber does not manage",
        "It was captured before lemonfiber took over, so what is inside it belongs to the setup \
         that was already here rather than to lemonfiber's own layout. Putting it back means \
         writing into directories lemonfiber does not manage, which is not something it will do \
         on your behalf. Nothing was touched.",
        Remedy::new("Unpack it yourself with tar -xzf, into the paths it names"),
    )
    .in_state(State::Guided)
    .with_detail(format!(
        "taken from the project {project}, covering {}",
        paths.join(", ")
    ))
}

/// The problem for an archive whose members would escape their area.
pub(crate) fn unsafe_paths(escaping: &[String]) -> Problem {
    Problem::new(
        UNSAFE,
        "This backup would write outside where it should",
        "One or more of its entries name a path that leaves the directory they belong in, which a genuine lemonfiber backup never does. It is refused, and nothing was touched.",
        Remedy::new("Do not restore this archive; it is corrupt or was tampered with"),
    )
    .with_detail(escaping.join(", "))
}

/// The refusal for an archive holding an entry its unpacking would not write, as `fault`
/// says.
pub(crate) fn unsafe_entry(fault: &Fault) -> Problem {
    Problem::new(
        UNSAFE,
        "This backup holds an entry lemonfiber will not write",
        "One of its entries leaves the directory it belongs in, or is a link, which a genuine \
         lemonfiber backup never holds. It is refused, and nothing was touched.",
        Remedy::new("Do not restore this archive; it is corrupt or was tampered with"),
    )
    .with_detail(fault.message.clone())
}

/// The refusal for a restore of one service, `name`, that this machine does not run.
pub(crate) fn unknown_service(name: &str) -> Problem {
    Problem::new(
        UNSAFE,
        "This backup is of a service this machine does not run",
        "It restores one service, and neither the stack nor any installed plugin runs a service \
         by that name, so there is nowhere it belongs. It is refused, and nothing was touched.",
        Remedy::new(
            "Install the plugin that runs this service and restore again, or restore a backup \
             of a service this machine runs",
        ),
    )
    .with_detail(name.to_owned())
}

/// The problem for a restore that would land on a different data root.
pub(crate) fn needs_repoint(relocation: &Relocation) -> Problem {
    Problem::new(
        NEEDS_REPOINT,
        "This backup was taken against a different data root",
        "Restoring it unchanged would keep the data-root setting the backup was taken with, which names a location that is not on this machine. Accepting re-pointing continues the restore and records that it must use this machine's data root instead.",
        Remedy::new("Re-run the restore accepting the re-point to continue"),
    )
    .in_state(State::Guided)
    .with_detail(format!("was {}, now {}", relocation.was, relocation.now))
}

/// The problem for an archive that could not be unpacked.
pub(crate) fn not_restored(fault: &Fault) -> Problem {
    Problem::new(
        NOT_RESTORED,
        "The backup could not be unpacked",
        "The restore was stopped part-way through writing the configuration back. Run it again once the cause is fixed; a seed afterwards will reconcile anything left half-written.",
        Remedy::new("Check the configuration location is writable and restore again"),
    )
    .with_detail(fault.message.clone())
}
