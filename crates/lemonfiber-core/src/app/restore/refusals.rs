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

use std::path::{Path, PathBuf};

use crate::archive::Fault;
use crate::backup::releases::Release;
use crate::backup::{Grounds, Relocation};
use crate::error::codes::config::CONFIG_NOT_WRITTEN;
use crate::error::codes::restore::{
    CLAIM_UNFORGOTTEN, CORRUPT, INCOMPATIBLE, NEEDS_REPOINT, NEWER_DATA, NOT_KEPT_HERE, NOT_OURS,
    NOT_REPOINTED, NOT_RESTORED, NOWHERE_KEPT, TOO_NEW, UNSAFE,
};
use crate::error::{Problem, Remedy, State};
use crate::held::Refused;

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

/// The refusal for settings of a backup that could not be pointed at this machine before they
/// were put in place.
pub(crate) fn not_repointed(cause: &Problem) -> Problem {
    Problem::new(
        NOT_REPOINTED,
        "The backup was not restored: its settings could not be pointed at this machine's data \
         root",
        "The settings in the backup name the data root it was taken with, which is not here, \
         and they are changed before anything is put in place. That failed, so nothing was \
         moved and everything is as it was.",
        Remedy::new("Check the configuration directory can be written, then restore again"),
    )
    .in_state(State::Guided)
    .caused_by(cause.clone())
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

/// The refusal for files of `was`, a later release of a service than `now`, which this machine
/// runs.
pub(crate) fn newer_data(was: &Release, now: &Release) -> Problem {
    let service = &was.service;
    let remedy = match &now.plugin {
        Some(plugin) => Remedy::new(format!("Update {plugin} first, then restore"))
            .with_detail(format!("lemonfiber plugin update {plugin}")),
        None => Remedy::new("Update lemonfiber first, then restore"),
    };
    Problem::new(
        NEWER_DATA,
        format!(
            "This backup holds the files of {service} {}, and this machine runs {service} {}",
            was.called, now.called
        ),
        format!(
            "A release often cannot read what a later one wrote, and {service} might not start or \
             lose some of it. Nothing was stopped and nothing was changed."
        ),
        remedy,
    )
    .in_state(State::Guided)
}

/// The problem for an archive in a format this build cannot restore.
pub(crate) fn incompatible(detail: &str) -> Problem {
    Problem::new(
        INCOMPATIBLE,
        "This backup is not in a format this lemonfiber can restore",
        "Restoring it could leave the configuration in a state neither version expects, so it is refused. Nothing was touched.",
        Remedy::new("Restore it with the lemonfiber version that made it"),
    )
    .in_state(State::Guided)
    .with_detail(detail.to_owned())
}

/// `refused`, with how the files in the archive at `archive` are put back by hand on `grounds`
/// where its format is what stands in the way, unpacked in `beside` first.
pub(crate) fn by_hand(
    refused: Box<Problem>,
    archive: &Path,
    beside: &Path,
    grounds: &Grounds,
) -> Box<Problem> {
    if refused.code != INCOMPATIBLE {
        return refused;
    }
    let quoted = |path: &Path| format!("'{}'", path.display().to_string().replace('\'', "'\\''"));
    let unpacked = format!(
        "mkdir -p {0} && tar -xzf {1} -C {0}",
        quoted(beside),
        quoted(archive)
    );
    let copied = |area: &str, into: &Path| {
        format!(
            "mkdir -p {0} && cp -R {1}/. {0}",
            quoted(into),
            quoted(&beside.join(area))
        )
    };
    let ways = [
        ("Or take its files out by hand: unpack it beside", unpacked),
        (
            "Then stop the stack, and copy what it has of the services back",
            copied("services", &grounds.services()),
        ),
        (
            "Copy the stack back, where it unpacked one",
            copied("stack", grounds.project()),
        ),
        (
            "Copy lemonfiber's own configuration back, where it unpacked one",
            copied("config", grounds.configuration()),
        ),
    ];
    Box::new(ways.into_iter().fold(*refused, |refused, (way, command)| {
        refused.or_try(Remedy::new(way).with_detail(command))
    }))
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

/// The refusal for files of `service` that were not unpacked, or did not come back as the
/// backup holds them.
pub(crate) fn unreturned(service: &str, why: &Refused) -> Problem {
    Problem::new(
        CONFIG_NOT_WRITTEN,
        "The backup was not restored: a service's files could not be put back as they were",
        "A service's files are unpacked by Docker beside what they replace, and held to the \
         backup before anything is moved. That did not come out the same, so nothing was moved \
         and everything is as it was.",
        Remedy::new(
            "Check that Docker answers and that the location named below has room, then restore \
             again",
        )
        .with_detail("docker info"),
    )
    .in_state(State::Guided)
    .with_detail(format!("{service}: {why}"))
}

/// The refusal for a restore that would replace what is at `at`, where a removal had left a
/// file of lemonfiber's own and something else is now.
pub(crate) fn occupied(at: &Path) -> Problem {
    Problem::new(
        CONFIG_NOT_WRITTEN,
        "The backup was not restored: something that is not lemonfiber's is in the way",
        "A removal had left a file of lemonfiber's own where a service's files go back to. What \
         is there now is not that file, so it was left alone, and everything is as it was.",
        Remedy::new("Move it somewhere else, then restore again"),
    )
    .in_state(State::Guided)
    .with_detail(at.display().to_string())
}

/// The refusal for a restore whose copy could not take its place at `at`, everything being as
/// it was.
pub(crate) fn not_switched(at: &Path, why: &std::io::Error) -> Problem {
    Problem::new(
        CONFIG_NOT_WRITTEN,
        "The backup was not restored: what it holds could not be put in its place",
        "The whole backup was unpacked beside what it replaces, and one part of it could not \
         be put in its place. Every part that had been was put back, so everything is as it was.",
        Remedy::new("Check the location named below can be written, then restore again"),
    )
    .in_state(State::Guided)
    .with_detail(format!("{}: {why}", at.display()))
}

/// The refusal for a restore that could neither be finished nor put back, since `left` lies
/// where it does not belong.
pub(crate) fn astray(at: &Path, why: &std::io::Error, left: &[(PathBuf, PathBuf)]) -> Problem {
    let left: Vec<String> = left
        .iter()
        .map(|(lies, belongs)| {
            format!(
                "{} holds what the backup has, and what it replaced lies at {}",
                belongs.display(),
                lies.display()
            )
        })
        .collect();
    Problem::new(
        NOT_RESTORED,
        "The backup was put back in part, and what it replaced could not all be put back",
        "One part could not be put in its place, and undoing the others failed too. Nothing is \
         lost: what is named below lies beside where it belongs. The next command that changes \
         something tries again to put everything back as it was.",
        Remedy::new("Check the locations named below can be written, then run any command again")
            .with_detail("lemonfiber down"),
    )
    .with_detail(format!("{}: {why}; {}", at.display(), left.join("; ")))
}

/// The refusal of every command that changes something while a restore that was cut off, whose
/// record is at `at`, could not be settled.
pub(crate) fn unmended(at: &Path, why: &std::io::Error) -> Problem {
    Problem::new(
        NOT_RESTORED,
        "A restore was cut off, and what it left could not be settled",
        "Some of what stands here may be from the backup and some from before it, so nothing is \
         started or changed on top of that. The record of what was where is kept.",
        Remedy::new("Check that what is named below can be read and written, then run this again"),
    )
    .with_detail(format!("{}: {why}", at.display()))
}
