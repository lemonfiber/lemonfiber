//! What lemonfiber changed, so it can be undone.
//!
//! Every write a subsystem makes to a service or to configuration is recorded
//! here with enough context to reverse exactly that change and nothing else.
//! Rolling back one change is the point; an all-or-nothing restore is what
//! backups are for.
//!
//! The record is data, not I/O: a change carries what undoing it needs, and the
//! surface stamps the time and persists the log. Reversing is described here and
//! carried out there, so the whole of the undo logic runs in a test with no
//! service and no disk.
//!
//! What a setting held before and after is exactly what putting it back writes, so
//! some of these records hold a credential. They are kept sealed on disk and clear
//! in memory — see [`sealing`] for why that is the boundary, and for what sealing
//! them does and does not protect against.

mod acting;
mod keeping;
pub mod sealing;
mod undoing;
mod watching;

use serde::{Deserialize, Serialize};

use crate::instant::Instant;

pub use acting::{Action, Undo};
pub use keeping::{horizon, kept, runs, RUNS_KEPT};
pub use sealing::{is_sealed, Seal, KEY_FILE};
pub(crate) use sealing::{scrubbed, store_of};

/// Every operation lemonfiber journals its own changes under.
///
/// Held together because a journal on disk can carry a plugin's writes under the
/// plugin's bare id, and whether such an entry is the plugin's is asked by whether that
/// id is one of these. An operation missing here is one a plugin of the same name
/// could take changes from on its way out.
pub const OPERATIONS: [&str; 13] = [
    crate::wizard::APPLY,
    crate::app::project::OPERATION,
    crate::overlay::OPERATION,
    crate::seed::OPERATION,
    crate::repair::OPERATION,
    crate::wiring::OPERATION,
    crate::app::putting_back::OPERATION,
    crate::update::run::OPERATION,
    crate::app::forwarding::OPERATION,
    crate::settings::OPERATION,
    crate::app::credentials::OPERATION,
    crate::quality::OPERATION,
    crate::automations::FILTERING,
];

/// A change lemonfiber made, recorded so it can be reversed — exactly this one.
///
/// Carries the four things a reversal and a readable history both need: when it
/// happened, what made it, what it changed, and — inside the kind — the values
/// before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// When it was made.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub at: Instant,
    /// The operation that made it — a seed, a reconfigure, an applied fix — so a
    /// browsable history reads as what happened rather than as bare diffs.
    pub operation: String,
    /// The service or file the change was made to.
    pub target: String,
    /// What was done, and what reversing it requires.
    pub kind: Kind,
}

/// What a change did, holding what undoing it needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Kind {
    /// A resource was created; undoing removes exactly the one created, named by
    /// the identifier the service returned rather than by a label that could
    /// match another.
    Created {
        /// The kind of resource, such as `downloadclient`.
        resource: String,
        /// The identifier the service gave it.
        id: String,
    },
    /// A value was set; undoing restores what it was, or removes it where there
    /// was nothing before.
    Set {
        /// The setting that was changed.
        key: String,
        /// What it held before, if anything.
        previous: Option<String>,
        /// What it was set to.
        current: String,
    },
    /// A filesystem path was created — a directory made, a stack written out.
    /// Undoing removes it. Only a path lemonfiber itself created is ever recorded
    /// this way, so undoing never removes something that was already there.
    Made {
        /// The path that was created.
        path: String,
    },
    /// A region was written into a file lemonfiber does not own the whole of — a
    /// bounded stretch of it, marked out as lemonfiber's (see [`crate::region`]).
    /// Undoing takes out exactly the region and nothing around it.
    ///
    /// Apart from [`Self::Made`], which is a path lemonfiber created and can remove
    /// whole. A region sits in a file that was there before and stays after, among
    /// lines that are somebody else's, so what a reversal may take is bounded by the
    /// markers and by what was written between them — kept here as a checksum, so a
    /// region somebody has edited since is told apart from the one that was written.
    Region {
        /// The file the region is in.
        path: String,
        /// The same file beneath the stack directory, as the record of what lemonfiber
        /// materialised names it, so taking the region out keeps that record true.
        key: String,
        /// Whose region it is, as its markers name it.
        owner: String,
        /// The checksum of what was written between the markers.
        written: u32,
    },
    /// A file lemonfiber owns the whole of was written over: the project, or the record of
    /// what is installed. Undoing writes back what it held before.
    ///
    /// Only while the file still holds what was written, kept here as a checksum, so a
    /// file somebody has written since is told apart from the one this change left.
    Rewritten {
        /// The file that was written over.
        path: String,
        /// What it held before.
        previous: String,
        /// The checksum of what was written in its place.
        written: u32,
    },
    /// A starting file a plugin's service reads one of its minted secrets from was written
    /// with a new value of it. Undoing writes the value the secret store holds back where
    /// the shipped file puts the placeholder.
    ///
    /// Only while the line it stands on holds the value written. What the file held is never
    /// kept, only a checksum of it: the file holds the secret.
    Seeded {
        /// The file that was written.
        path: String,
        /// The plugin the secret is of.
        plugin: String,
        /// The secret, by its id.
        secret: String,
        /// The checksum of what was written.
        written: u32,
    },
    /// A service's state was moved from one path to another, beneath the project
    /// directory. Undoing moves it back, only where nothing has taken its old place.
    Moved {
        /// Where it was.
        from: String,
        /// Where it is now.
        to: String,
    },
    /// A value in lemonfiber's environment file was moved from one key to another as it
    /// stood. Undoing moves it back, only where the key it went to holds a value and the
    /// key it left holds none. The value is not kept here, since it may be a credential.
    Renamed {
        /// The key it was under.
        from: String,
        /// The key it is under now.
        to: String,
    },
    /// The state a service kept in a volume the engine holds was copied into its mount
    /// tree. The volume was never changed, so undoing it puts nothing back.
    Copied {
        /// The volume, by the engine's name.
        volume: String,
        /// Where the copy is.
        to: String,
    },
    /// A service was moved from one pinned version to another.
    ///
    /// The largest change this product makes to a machine, and the only one whose
    /// reversal turns on something no later reading can recover. Which version a
    /// service is standing on can be asked of the engine at any time; whether *this*
    /// run is what moved it there, and what it was standing on before, cannot be —
    /// so both are written down as it happens.
    ///
    /// Only a service that actually ran on the new version is recorded this way. One
    /// whose image never arrived, or that the run halted before reaching, is standing
    /// exactly where it was, and an entry claiming it moved would be a reversal
    /// offered for a change nobody made.
    Pinned {
        /// The version it was standing on before the run.
        previous: String,
        /// The version it was moved to.
        current: String,
        /// Where the capture taken before anything was started was written.
        ///
        /// Kept with the change rather than looked up afterwards, because the run
        /// that took it is the only thing that knows which capture belongs to this
        /// move — a later reader would find the newest one, which may have been
        /// taken for something else entirely.
        backup: Option<String>,
    },
    /// A setting *inside a service* was changed — one field of one resource the
    /// service holds. Undoing puts the field back through the service's own API.
    ///
    /// Apart from [`Self::Set`], which is a value in lemonfiber's environment file.
    /// The two read alike and are reversed nothing alike: one is a line in a file
    /// anything can write, the other needs the service that owns it. Recording a
    /// service's field as a `Set` would have a reversal write the field's name into
    /// the environment file and leave the service exactly as it was.
    Configured {
        /// The kind of resource, such as `downloadclient`.
        resource: String,
        /// The identifier the service assigned it.
        id: String,
        /// The field of that resource that was changed.
        field: String,
        /// What it held before, if anything.
        previous: Option<String>,
        /// What it was changed to.
        current: String,
    },
    /// A key was minted for a program to reach the web surface with. Undoing revokes
    /// it.
    ///
    /// The secret is not here and could not be: it is never kept anywhere, and what
    /// putting a mint back needs is only which key to revoke.
    KeyMinted {
        /// The key's name, which identifies it for good.
        name: String,
        /// What it admits, as every surface writes a scope.
        scope: String,
    },
    /// A key minted as a claim was collected, and its secret minted in the reply that
    /// collected it. Undoing revokes it, taking the key back from whatever collected it.
    KeyCollected {
        /// The key's name.
        name: String,
        /// What it admits.
        scope: String,
    },
    /// A key was revoked. Nothing undoes it: a revoked key is never made good again,
    /// and whatever still needs one is minted a new one.
    KeyRevoked {
        /// The key's name.
        name: String,
        /// What it admitted.
        scope: String,
    },
    /// A device key was registered, to prove the operator from a phone. Undoing revokes
    /// it.
    DeviceKeyRegistered {
        /// The device key's name, which identifies it for good.
        name: String,
        /// Where it lives, as its attestation said.
        backing: String,
    },
    /// A device key was revoked. Nothing undoes it: a revoked device key is never made
    /// good again, and the phone registers a new one.
    DeviceKeyRevoked {
        /// The device key's name.
        name: String,
    },
    /// A push endpoint was registered. Nothing undoes it from here: removing one is its own
    /// act, and says so.
    PushEndpointRegistered {
        /// The endpoint's name.
        name: String,
    },
    /// A push endpoint was removed. Nothing undoes it: only the phone holds what a
    /// registration is made from.
    PushEndpointRemoved {
        /// The endpoint's name.
        name: String,
    },
    /// Authenticator metadata was imported, replacing the file kept. Nothing undoes it: an
    /// older file would bring back what the newer one changed, and is refused.
    DeviceKeyMetadataImported {
        /// The serial number the file gives itself.
        serial: u64,
    },
    /// A member let a device of theirs in on their own account by the code it showed,
    /// recorded by the member alone and never by the code. Nothing undoes it from here: the
    /// device holds its own session at the media server.
    DeviceApproved {
        /// The member, by the name they are known by.
        member: String,
    },
    /// A setting in the settings store was recorded or cleared.
    Setting {
        /// The setting's name.
        name: String,
        /// What it held before, if anything.
        previous: Option<String>,
        /// What it holds now, or nothing where it was cleared.
        current: Option<String>,
        /// The environment file's setting it was moved out of, where it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filed: Option<String>,
        /// What it fell back to while it held no operator value, as it was at the act.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<crate::model::SettingDefault>,
    },
    /// A secret in the secret store was kept, replaced or forgotten, recorded by
    /// fingerprints alone.
    Secret {
        /// The secret's name.
        name: String,
        /// Where its value came from.
        from: String,
        /// The fingerprint of what it held before, if anything.
        previous: Option<String>,
        /// The fingerprint of what it holds now, or nothing where it was forgotten.
        current: Option<String>,
        /// The environment file's setting it was moved out of, where it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filed: Option<String>,
    },
    /// An announce filter lemonfiber keeps was made, changed or removed. Undoing puts back
    /// what was kept, only where what this change left is still kept.
    Filtered {
        /// The filter, by the id lemonfiber gave it.
        id: String,
        /// What was kept before, if anything.
        previous: Option<Box<crate::ports::service::AnnounceRule>>,
        /// What is kept now, or nothing where it was removed.
        current: Option<Box<crate::ports::service::AnnounceRule>>,
        /// The revision the change left it at, which tells two changes of one moment apart;
        /// none on the record of a reversal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<String>,
    },
    /// A credential of another service was granted to a third-party plugin, or a grant
    /// it held was ended, recorded by the setting the credential is held under.
    Granted {
        /// The plugin it was granted to.
        plugin: String,
        /// The grant, by the setting the credential is held under.
        grant: crate::plugin::Grant,
        /// Whether it was given, rather than ended.
        given: bool,
    },
    /// The certificate the web surface presents to paired phones was replaced, recorded by
    /// the SHA-256 of the one it replaced. Nothing undoes it: every phone paired against
    /// that one is paired again with new material.
    Repinned {
        /// The SHA-256 of the certificate it replaced, where one was kept and could be read.
        previous: Option<String>,
    },
    /// The certificate the media server presents at its internal TLS port was replaced,
    /// recorded by the SHA-256 of each. Nothing undoes it: putting the old one back is a
    /// replacement of its own, handed to every holder of a media server credential first.
    Certified {
        /// The media server's service.
        service: String,
        /// The SHA-256 of the certificate it replaced, where there was one.
        previous: Option<String>,
        /// The SHA-256 of the certificate in force now.
        current: String,
    },
    /// The operator's overlay was written, changed or taken away, recorded by the
    /// fingerprint of what it held. Nothing undoes it: the file is the operator's.
    Overlaid {
        /// The overlay.
        path: String,
        /// The fingerprint of what it held before, or nothing where there was none.
        previous: Option<String>,
        /// The fingerprint of what it holds now, or nothing where it was taken away.
        current: Option<String>,
    },
    /// One of lemonfiber's own guards was moved from the stack's own service onto its
    /// plugin, or to the copy of it a release ships, which that release does for good.
    MovedInPlace {
        /// The stack's own service the guard's plugin took the place of.
        service: String,
        /// The release that moved it.
        release: String,
    },
    /// A curator dropped a stuck download from its client and blocklisted its release,
    /// then searched for the title again. Undoing asks it to grab that release again.
    ///
    /// The release is its fingerprint and never its identity, which can carry an
    /// indexer's key.
    Unqueued {
        /// The kind of media the curator filed it as.
        kind: crate::ports::media::TitleKind,
        /// The curator's id for the title.
        title: crate::ports::service::CuratorId,
        /// The release's fingerprint.
        release: String,
    },
    /// Library cleanup asked a curator to delete one file of a title, recorded before it
    /// was asked. Nothing undoes it: a fresh request fetches the title again.
    Cleaned {
        /// The kind of media the curator files the title as.
        kind: crate::ports::media::Kind,
        /// The curator's id for the title.
        title: crate::ports::service::CuratorId,
        /// What the title is called, as the curator holds it.
        name: String,
        /// The episodes the file holds; none for a film.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        episodes: Vec<crate::ports::service::EpisodeNumbers>,
        /// Where the file was, as the curator held it.
        path: String,
        /// The plan it was applied from, by its id.
        plan: String,
        /// The rule that chose it.
        rule: crate::model::CleanupRule,
        /// What the household's playback said of it, naming nobody; absent once the viewing
        /// history was deleted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        evidence: Option<crate::model::CleanupEvidence>,
    },
    /// A curator was asked for what a household member asked for of music or books.
    /// Undoing removes it from the curator, where the curator held none of it before.
    Asked {
        /// What was asked for.
        unit: crate::collected::Unit,
        /// The curator's reference for it.
        reference: String,
        /// The ask the core keeps for it, by its reference.
        kept: String,
        /// Whether the curator held none of it before.
        whole: bool,
    },
    /// A curator was asked to delete every file of a title an undo took back, recorded with
    /// what became of them. Nothing undoes it: no copy of them is kept.
    Deleted {
        /// The title, its files before, and what became of them.
        files: Box<crate::app::putting_back::Deleting>,
    },
    /// A quality sync's diff for one curator, recorded before it was applied, or the first
    /// preset a sync was handed with no diff while its catalogue could not be read. Nothing
    /// undoes it: what a curator held before a sync is the catalogue's to put back, by
    /// syncing again.
    QualitySynced {
        /// The curator, by name.
        curator: String,
        /// What the apply creates, changes and removes.
        diff: crate::model::SyncDiff,
        /// The preset handed with no diff, and why; absent where the diff was made.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unread: Option<Unread>,
    },
    /// A service was started again so it takes up what its adapter applied.
    Restarted {
        /// The service.
        service: String,
    },
    /// A service declaring egress was handed its way out of the machine, recorded by the
    /// route it held and the one it was handed. Nothing undoes it: the next apply hands it
    /// the route the stack comes to again.
    RoutedOut {
        /// The service.
        service: String,
        /// The route it held.
        previous: crate::ports::service::RouteOut,
        /// The route it was handed.
        current: crate::ports::service::RouteOut,
    },
    /// A service was started or stopped: a part a choice of filler took out of its form,
    /// or brought back to it.
    Ran {
        /// The service.
        service: String,
        /// Whether it was left running.
        running: bool,
    },
}

/// The first preset a quality sync was handed for a curator with no diff, because the
/// sync's catalogue could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unread {
    /// The preset handed, by the name it is stored under.
    pub preset: String,
    /// Why the catalogue could not be read, in the sync's words, masked.
    pub why: String,
}

/// The record of what lemonfiber changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Journal {
    changes: Vec<Change>,
}

impl Journal {
    /// An empty journal.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A journal restored from changes read back, as from the log on disk.
    #[must_use]
    pub fn replay(changes: Vec<Change>) -> Self {
        Self { changes }
    }

    /// Record a change.
    pub fn record(&mut self, change: Change) {
        self.changes.push(change);
    }

    /// The changes, in the order they were made — the order to write the log in.
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// The undos that reverse every change, most recent first.
    ///
    /// Last in, first out, because a later change may rest on an earlier one — a
    /// root folder registered into a service, after that service's own wiring —
    /// so unwinding in the order the changes were made would try to remove a thing
    /// still depended on.
    #[must_use]
    pub fn rewind(&self) -> Vec<Undo> {
        self.changes
            .iter()
            .rev()
            .filter(|change| !change.wrote_nothing())
            .map(Change::undo)
            .collect()
    }
}

#[cfg(test)]
mod tests;
