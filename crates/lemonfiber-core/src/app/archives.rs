//! What this machine has kept, so an archive can be picked rather than remembered.
//!
//! The half of a restore that comes before naming one. A surface with a filesystem
//! in front of it lists the backups directory for itself; a surface without one has
//! no way to find out what it may name, and a name that cannot be discovered is a
//! request that cannot be made. So the listing is a command like any other and both
//! surfaces read the same one, which is what stops a browser carrying its own idea
//! of what is on this disk.
//!
//! Names in the order they were taken, and which of them this lemonfiber cannot put back,
//! read from what each says of itself at its very beginning. What an archive *holds* is
//! answered by naming it to a restore, which touches nothing until it is agreed to.

use serde::Serialize;

use crate::archive::Fault;
use crate::backup::{Compatibility, Manifest, SCHEMA};
use crate::error::{Problem, Remedy, State};

use super::Ctx;
use crate::error::codes::backup::{NOT_LISTED, NOWHERE_KEPT};

/// The archives this machine has kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Listing {
    /// Each one by the name it was written under, newest first.
    ///
    /// The name is the whole of what another surface needs: it is what a restore
    /// asks for, and it carries the moment the archive was taken and what it
    /// covers, because that is how a capture names one.
    pub archives: Vec<String>,
    /// Each of them a restore by this lemonfiber refuses, and why.
    pub not_restorable: Vec<NotRestorable>,
}

/// An archive a restore refuses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct NotRestorable {
    /// The name it was written under.
    pub name: String,
    /// Why it is refused.
    pub why: String,
}

/// Why this build cannot restore the archive that says `manifest` of itself, where it cannot.
fn refused(manifest: Result<Manifest, Fault>) -> Option<String> {
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(fault) => return Some(format!("it cannot be read: {}", fault.message)),
    };
    match Compatibility::assess(&manifest, env!("CARGO_PKG_VERSION"), SCHEMA) {
        Compatibility::Compatible | Compatibility::Downgrade { .. } => None,
        Compatibility::TooNew { archive, .. } => Some(format!(
            "it was made by lemonfiber {archive}, which is newer"
        )),
        Compatibility::Incompatible { detail } => Some(detail),
        Compatibility::NotOurs { project, .. } => Some(format!(
            "it holds the setup {project}, which lemonfiber does not manage"
        )),
    }
}

/// List the archives this machine has kept, newest first.
///
/// # Errors
///
/// Returns a [`Problem`] where this run has nowhere it keeps archives, or where
/// the directory it keeps them in could not be read.
pub async fn archives(ctx: &Ctx) -> Result<Listing, Box<Problem>> {
    let archiving = ctx.archives.as_ref().ok_or_else(|| Box::new(nowhere()))?;
    let mut existing = archiving
        .vault
        .existing(&archiving.paths.backups())
        .await
        .map_err(|fault| Box::new(not_listed(&fault)))?;

    // Newest first, which is the opposite of the order retention wants and the
    // order a person wants: the archive most often restored is the one taken last.
    // Ties fall back to the name so that two archives written within one second of
    // each other are listed the same way twice running.
    existing.sort_by(|one, other| {
        other
            .created_at
            .cmp(&one.created_at)
            .then_with(|| one.name.cmp(&other.name))
    });
    let archives: Vec<String> = existing.into_iter().map(|found| found.name).collect();
    let mut not_restorable = Vec::new();
    for name in &archives {
        let at = archiving.paths.backups().join(name);
        if let Some(why) = refused(archiving.vault.read_manifest(&at).await) {
            not_restorable.push(NotRestorable {
                name: name.clone(),
                why,
            });
        }
    }
    Ok(Listing {
        archives,
        not_restorable,
    })
}

/// The refusal for a run that cannot say where its own files go.
fn nowhere() -> Problem {
    Problem::new(
        NOWHERE_KEPT,
        "This run has nowhere it knows to look for backups",
        "Backups are kept in lemonfiber's own directory, and this machine would not say where \
         that is — so there is nowhere to read a list of them from.",
        Remedy::new("Set a home directory for this user and run it again"),
    )
    .in_state(State::Guided)
}

/// The refusal for a backups directory that would not be read.
fn not_listed(fault: &Fault) -> Problem {
    Problem::new(
        NOT_LISTED,
        "The backups kept here could not be listed",
        "The directory lemonfiber keeps backups in would not be read, so what is in it is not \
         known. Nothing was touched.",
        Remedy::new("Check the backups directory is readable and ask again"),
    )
    .in_state(State::Guided)
    .with_detail(fault.message.clone())
}

#[cfg(test)]
mod tests;
