//! Writing and reading the archive a backup lives in.
//!
//! Here rather than in `lemonfiber-ports` with the other seams, and for the reason the
//! notify port is: it speaks in backup's own terms, and a manifest is not vocabulary — it
//! has behaviour, so its type and its methods cannot live in different crates. A port whose
//! nouns carry logic belongs beside them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use crate::backup::{Existing, Item, Manifest};
use crate::config::paths::Paths;
use crate::copying::Meter;
use crate::held::passage::{passage, Exit};

/// The room a capture would take, against what is free where it would be written.
///
/// Both figures come from one reading so they describe the same moment: a capture
/// checked against a free-space figure measured a second apart could still fill a
/// disk that filled between the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    /// The bytes the captured trees are estimated to occupy.
    pub needed: u64,
    /// The bytes free on the volume the archive would be written to.
    pub available: u64,
}

impl Space {
    /// Whether the capture fits with `headroom` bytes still to spare.
    ///
    /// Headroom because an archive is written into the same space it is measured
    /// against, and a capture that used the last free byte would leave the volume
    /// it was meant to protect with nothing to work in.
    #[must_use]
    pub const fn fits(&self, headroom: u64) -> bool {
        self.available >= self.needed.saturating_add(headroom)
    }
}

/// What was found where an item is copied from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// At least one file.
    Held,
    /// It is there, and holds no file.
    Empty,
    /// Nothing is there.
    Absent,
    /// It is there, and this user cannot say what it holds.
    Unsettled {
        /// Why not, with the path it is about.
        why: String,
    },
}

/// What a backup's archive holds beside its manifest.
#[derive(Debug)]
pub struct Contents {
    /// Each thing read as this user.
    pub items: Vec<Item>,
    /// The services' own directories, as an archive the engine's copy of them is written
    /// into, each entry under the name it is to have.
    pub services: Exit,
}

impl Contents {
    /// The contents of an archive that holds `items` and no service's directories.
    #[must_use]
    pub fn of(items: &[Item]) -> Self {
        let (entrance, services) = passage();
        let _ = entrance.done();
        Self {
            items: items.to_vec(),
            services,
        }
    }
}

/// An archive operation could not be completed, in the platform's own words.
///
/// One shape for every refusal, as with a filesystem fault: the executor decides
/// what a failure *at a given step* means — a write that fails stops the capture,
/// a prune that fails does not — so the distinction is about which call failed,
/// not about how the operating system worded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// The platform's own description of what went wrong.
    pub message: String,
    /// The entry of an archive refused as unsafe to write, where that is what was
    /// refused: one that lies outside where it may be written, or is a link.
    pub refused: Option<String>,
    /// Whether an unpacking had moved anything over what it restores when this was
    /// raised.
    pub committed: bool,
    /// Whether this was raised writing on this machine, rather than reading the archive.
    pub writing: bool,
    /// What a restore that stopped part-way left where an unpacking would commit, where
    /// that is what was refused.
    pub left: Option<String>,
}

impl Fault {
    /// A fault carrying the platform's description of it.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            refused: None,
            committed: false,
            writing: false,
            left: None,
        }
    }

    /// The refusal to commit over `path`, which a restore that stopped part-way left.
    #[must_use]
    pub fn left(path: &std::path::Path, message: impl Into<String>) -> Self {
        Self {
            left: Some(path.display().to_string()),
            ..Self::new(message)
        }
    }

    /// The same fault, raised writing on this machine rather than reading the archive.
    #[must_use]
    pub fn while_writing(self) -> Self {
        Self {
            writing: true,
            ..self
        }
    }

    /// The same fault, raised once an unpacking had moved something over what it
    /// restores.
    #[must_use]
    pub fn once_committed(self) -> Self {
        Self {
            committed: true,
            ..self
        }
    }

    /// The refusal of the archive entry `entry` as unsafe to write, named with `/` between
    /// its components whatever the platform.
    #[must_use]
    pub fn refused(entry: &std::path::Path, message: impl Into<String>) -> Self {
        let named: Vec<_> = entry
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect();
        Self {
            message: message.into(),
            refused: Some(named.join("/")),
            committed: false,
            writing: false,
            left: None,
        }
    }
}

/// Writes, measures, lists and prunes backup archives.
///
/// Each method is one operation the capture executor sequences, so the executor's
/// ordering — measure, then write, then prune the surplus — is decided above the
/// port where a fake drives every branch of it, and only the packing and the
/// disk reads themselves are left to the one real implementation.
#[async_trait]
pub trait Archive: Send + Sync {
    /// Measure the room `items` would take against what is free at `dir`.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the trees could not be walked or the free space
    /// not read.
    async fn space(&self, dir: &Path, items: &[Item]) -> Result<Space, Fault>;

    /// What each of `items` holds to copy, apart from what it leaves out, in the order given.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where they could not be looked for at all.
    async fn found(&self, items: &[Item]) -> Result<Vec<Found>, Fault>;

    /// Write an archive at `dest` holding `manifest` and `contents`.
    ///
    /// Atomic against failure: `dest` is left either the complete archive or
    /// absent, never a truncated one — written to a temporary name and renamed
    /// into place, so a stop part-way leaves nothing a later listing would mistake
    /// for a good backup. An archive already at `dest` is not overwritten; a
    /// same-named capture is refused rather than silently replacing it.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the archive could not be created or written, where an
    /// item is not there, where the services' copy broke off, or where one already exists at
    /// `dest`.
    ///
    /// Each entry of an item is told to `meter` as it is written, and each file's bytes as
    /// they are read into the archive, so the copy's reading follows it and its limit holds
    /// it. What writes the services' copy tells its own.
    async fn write(
        &self,
        dest: &Path,
        manifest: &Manifest,
        contents: Contents,
        meter: Arc<dyn Meter>,
    ) -> Result<(), Fault>;

    /// Write an archive at `dest` holding these named files, whose contents are in hand
    /// rather than on disk.
    ///
    /// A support bundle is generated, not copied: its files are a diagnosis rendered, a
    /// configuration redacted, a page describing the rest. None of them exist anywhere to
    /// be pointed at, and staging them on disk to be picked up again would put the
    /// redacted contents somewhere they would have to be cleaned up from afterwards.
    ///
    /// Atomic against failure and refusing an existing `dest`, exactly as a capture is,
    /// and for the same reason: a bundle half-written is a bundle somebody sends.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the archive could not be created or written, or where
    /// one already exists at `dest`.
    async fn write_files(&self, dest: &Path, files: &[(String, String)]) -> Result<(), Fault>;

    /// The backups already present in `dir`, for retention to prune from.
    ///
    /// Includes an archive written moments earlier, and gives each a `created_at`
    /// that sorts the most recent last, so retention run just after a capture sees
    /// the fresh archive as the newest and never the oldest to prune.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the directory could not be read.
    async fn existing(&self, dir: &Path) -> Result<Vec<Existing>, Fault>;

    /// Remove the pruned backup `name` from `dir`.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the archive could not be removed.
    async fn remove(&self, dir: &Path, name: &str) -> Result<(), Fault>;
}

/// Reads a backup archive back — its manifest, and its contents onto disk.
///
/// A trait of its own rather than more methods on [`Archive`], as with a
/// filesystem's watch: a restore reads and never writes a backup, a capture
/// writes and never reads one, and keeping them apart means each side is driven in
/// a test by a fake that answers only the question it is asked.
#[async_trait]
pub trait Reader: Send + Sync {
    /// Read the manifest from the archive at `src`, without unpacking it.
    ///
    /// This is the verification a restore does before it overwrites anything: an
    /// archive whose manifest cannot be read is corrupt, and is refused here
    /// rather than discovered half-way through a restore.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the archive is missing, unreadable, or does not
    /// hold a manifest this build understands.
    async fn read_manifest(&self, src: &Path) -> Result<Manifest, Fault>;

    /// Unpack the archive at `src`, writing each member under the directory its
    /// area names in `targets`.
    ///
    /// Sanitises every real entry itself, independently of any manifest: the
    /// manifest is read from the same untrusted archive and its member list need
    /// not match the bytes beside it, so a caller's manifest-level check is no
    /// guarantee about what unpacking actually writes. Each entry whose path
    /// contains `..`, is absolute, or is a symlink or hardlink pointing outside its
    /// target is refused rather than followed — the archive-traversal footgun a
    /// self-describing manifest cannot close.
    ///
    /// An entry that lies under none of the paths `targets` names is not written to a
    /// guessed place: each names the path inside the archive an entry must lie under,
    /// and a restore of one service names that service's alone. One outside them is
    /// refused rather than silently dropped, so a partial restore is never mistaken
    /// for a complete one. So is one of an area that would land in a directory another
    /// area restores, and an archive holding no file at all.
    ///
    /// Atomic against failure, as [`Archive::write`] is: it stages the contents and
    /// swaps them into place, so a fault part-way leaves the prior configuration
    /// intact rather than half-overwritten — a restore that fails is worse than one
    /// that refuses to start. Where a swap is not possible, any partial state left
    /// is reconciled by the seed a restore is always followed by.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`] where the archive could not be read, an entry would
    /// escape its target, an area is unrecognised, or a member could not be
    /// written.
    ///
    /// The bytes the archive holds are told to `meter` before anything is written, then
    /// each entry as it is written and its bytes as they are read out of the archive.
    async fn extract(
        &self,
        src: &Path,
        targets: &[(String, PathBuf)],
        meter: Arc<dyn Meter>,
    ) -> Result<(), Fault>;

    /// Unpack the archive at `src` as [`Reader::extract`] does, running `ready` once every
    /// entry has been read and found safe and before anything is overwritten.
    ///
    /// A reader that stages nothing runs `ready`, told so, before it unpacks.
    ///
    /// # Errors
    ///
    /// Returns what [`Reader::extract`] would, and `ready`'s own fault, with nothing
    /// overwritten.
    async fn extract_when(
        &self,
        src: &Path,
        targets: &[(String, PathBuf)],
        meter: Arc<dyn Meter>,
        ready: Ready,
    ) -> Result<(), Fault> {
        ready(&[])?;
        self.extract(src, targets, meter).await
    }
}

/// What runs once an archive is staged and before anything it holds is committed, given each
/// directory the restore replaces with where its copy is staged: none where nothing is staged.
pub type Ready = Box<dyn FnOnce(&[(PathBuf, PathBuf)]) -> Result<(), Fault> + Send>;

/// Both halves of one adapter: what writes archives and what reads them back.
///
/// [`Archive`] and [`Reader`] stay apart because each side is driven by a fake
/// that answers only the question it is asked. A run holds one thing that does
/// both, though, and two fields that must name the same adapter are two fields
/// that eventually do not — so the pair is named once here rather than at every
/// caller that holds it.
pub trait Vault: Archive + Reader {}

impl<T: Archive + Reader> Vault for T {}

/// How a run reaches the archives it keeps: where they are, and what writes them.
///
/// Held together because neither half means anything alone. An adapter with no
/// layout has nowhere to put an archive, and a layout with no adapter is a
/// directory nothing can write into — so a run either has both or has neither,
/// and the commands that need them say so once rather than twice.
///
/// Absent where this machine would not say where its own files go. That is not a
/// hypothetical: resolving the configuration home is the surface's job and it can
/// fail, and a run that could not resolve it has no backups directory to name.
#[derive(Clone)]
pub struct Archiving {
    /// The layout archives are written into, and restored back over.
    pub paths: Paths,
    /// What turns the chosen trees into an archive, and reads one back.
    pub vault: Arc<dyn Vault>,
}

#[cfg(test)]
mod tests;
