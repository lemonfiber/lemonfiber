//! Where lemonfiber keeps things.
//!
//! The *layout* is here — which directory holds the environment file, the
//! materialised stack, the per-service configuration, the backups. Where the
//! two base directories are is the surface's problem, because finding them means
//! asking the operating system and there is nothing to get wrong about it that a
//! test could catch.
//!
//! Splitting it there keeps the part that can be wrong pure: [`Paths::rooted`]
//! takes the bases and is a function over them, so the whole layout is
//! exercisable against a temporary directory on any platform.

use std::path::{Path, PathBuf};

/// Every location lemonfiber reads or writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    config: PathBuf,
    data: PathBuf,
}

/// The change journal's file name, named once so a caller placing it beside the
/// environment file — as a repair recording what it changed does — cannot place it
/// somewhere the reversal will not look.
pub(crate) const JOURNAL: &str = "journal.jsonl";

/// The file name of the last entry of the request gate's record a diagnosis read,
/// named once because a running check reaches it beside the environment file rather
/// than through this layout.
pub const GATE_READ: &str = "gate-read.json";

/// The install record's file name, named once for the reason the journal's is: the
/// command that writes it reaches it beside the environment file rather than through
/// this layout, so the two spellings have to be one.
pub const PLUGINS: &str = "plugins.json";

/// The file name of the record of every answer an installed plugin's adapter gave
/// outside its contract, named once for the reason the install record's is.
pub(crate) const NONCONFORMING: &str = "nonconforming.json";

/// The directory kept for each installed plugin: its manifest and its run proofs' starting files.
pub const STARTING_KEPT: &str = "plugin-starting";

/// The file name of the verdicts the doctor keeps for installed plugins' run proofs.
pub(crate) const RUN_VERDICTS: &str = "run-proofs.json";

/// The file name of the record of the newest catalogue index this machine verified,
/// named once for the reason the install record's is.
pub(crate) const CATALOGUE: &str = "catalogue.json";

/// The file name of the settings the operator recorded by name.
pub(crate) const SETTINGS: &str = "settings.json";

/// The file name of the secrets lemonfiber holds by name.
pub const SECRETS: &str = "secrets.json";

/// The directory each service's own secrets file is written in.
pub(crate) const SECRETS_FILES: &str = "env";

/// What the stack looked like when lemonfiber last wrote it.
pub(crate) const BASELINE: &str = "baseline.json";
/// What lemonfiber last materialised.
pub(crate) const MATERIALISED: &str = "materialised.json";
/// The operator's quality choice.
pub(crate) const QUALITY: &str = "quality.json";
/// When lemonfiber last wrote, confirmed and rehearsed each curator's quality profiles.
pub(crate) const QUALITY_SYNC: &str = "quality-sync.json";
/// Which subtitle providers lemonfiber leaves out of a subtitle finder's use, and why, what
/// each watched curator's library held, and what each finder's last test fetch came to.
pub(crate) const SUBTITLES: &str = "subtitles.json";
/// Whether the torrent client refused the cross-seed tool's credential since its proof last
/// saw it taken, and what that proof came to.
pub(crate) const CROSS_SEED: &str = "cross-seed.json";
/// When each announce filter was loaded, and what the announce proof came to.
pub(crate) const ANNOUNCE: &str = "announce.json";
/// What a subtitle fetch holds while it runs.
pub(crate) const SUBTITLES_FETCH: &str = "subtitles-fetch.lock";
/// The operator's notification choice.
pub(crate) const NOTIFICATIONS: &str = "notifications.json";
/// The operator's autostart answer.
pub(crate) const AUTOSTART: &str = "autostart.json";
/// Which restart of this machine lemonfiber last acted on.
pub(crate) const BOOT: &str = "boot.json";
/// The monitors lemonfiber provisioned in the outside watcher, by tag.
pub(crate) const WATCHER: &str = "watcher.json";
/// What the household declared about its line.
pub(crate) const BANDWIDTH: &str = "bandwidth.json";
/// Why each request was turned down.
pub(crate) const REFUSALS: &str = "refusals.json";
/// Every ask for music or books the core keeps.
pub(crate) const ASKS: &str = "household-asks.json";
/// Each request the core filed as the request service's owner, beside the member it was for.
pub(crate) const ASKED_AS_OWNER: &str = "asked-as-owner.json";
/// Every host a cover was fetched from.
pub(crate) const COVER_HOSTS: &str = "cover-hosts.json";
/// Why each member's search or ask was last not working, by the code of its cause.
pub(crate) const ASKING_FAULTS: &str = "asking-faults.json";
/// When each person was first handed a code.
pub(crate) const HANDOFFS: &str = "handoffs.json";
/// The choices whose cost was stated once.
pub(crate) const ACCEPTED: &str = "accepted.json";
/// The port the egress guard last forwarded to every torrent client.
pub(crate) const FORWARDED: &str = "forwarded.json";
/// Each unhealthy download's strikes, what the latest look at the queue found, and the
/// newest healing runs.
pub const HEALING: &str = "queue-healing.json";
/// What the update check remembers between runs.
pub(crate) const UPDATES: &str = "updates.json";
/// When each invitation was offered.
pub(crate) const INVITATIONS: &str = "invitations.json";
/// What the household agreed about the requests nobody rules on.
pub(crate) const EXPIRING: &str = "expiring.json";
/// What the operator has been told, and what is still owed them.
pub(crate) const OUTBOX: &str = "outbox.json";
/// Which containers lemonfiber stopped itself.
pub(crate) const HALTED: &str = "halted.json";
/// The public halves of the keys a phone proves the operator with.
pub const DEVICE_KEYS: &str = "device-keys.json";
/// The authenticator metadata the operator imported, as it was downloaded.
pub const DEVICE_KEY_METADATA: &str = "device-key-metadata.json";
/// The phones that asked to be woken, with the `WebPush` secret each is encrypted to.
pub const PUSH_ENDPOINTS: &str = "push-endpoints.json";
/// Every notification back-end the stack delivers to.
pub(crate) const NOTIFY_BACKENDS: &str = "notify-backends.json";
/// The secret each notification back-end is reached with.
pub(crate) const NOTIFY_SECRETS: &str = "notify-secrets.json";
/// The digest of the key each filler tells the core what happened with.
pub const NOTIFY_EVENTS: &str = "notify-events.json";
/// The keys other programs reach the web surface with, as digests.
pub const KEYS: &str = "keys.json";
/// When each of those keys was last used.
pub const KEYS_USED: &str = "keys-used.json";
/// Whose asking was taken away while the disk had no room.
pub(crate) const HELD_BACK: &str = "held-back.json";
/// Every repair lemonfiber carried out.
pub(crate) const REPAIRS: &str = "repairs.json";
/// The last day each member's client spoke to the media server.
pub const GRANTS: &str = "grants.json";
/// Each live stream the core opened for a member, until it is closed.
pub(crate) const TUNED: &str = "tuned.json";
/// What is wrong, and since when.
pub(crate) const CONDITIONS: &str = "conditions.json";
/// What each run-and-exit service's runs left, one record per service.
pub(crate) const SCHEDULED: &str = "scheduled";

impl Paths {
    /// The layout beneath a configuration base and a data base.
    ///
    /// The two are separate because they mean different things to the operating
    /// system and to the operator: configuration is small, hand-editable and
    /// worth backing up, and the data directory holds things that can be
    /// regenerated.
    #[must_use]
    pub fn rooted(config: &Path, data: &Path) -> Self {
        Self::at(&config.join(crate::PRODUCT), &data.join(crate::PRODUCT))
    }

    /// The layout beneath the two directories themselves, rather than the bases
    /// they sit in.
    ///
    /// What [`Self::rooted`] resolves to, and the way back for a caller that
    /// already holds the resolved pair — a running command knows where its
    /// environment file and its stack are, and both name a directory this layout
    /// is spelled beneath.
    #[must_use]
    pub fn at(config: &Path, data: &Path) -> Self {
        Self {
            config: config.to_path_buf(),
            data: data.to_path_buf(),
        }
    }

    /// The directory holding configuration.
    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.config
    }

    /// The directory holding everything that can be regenerated.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data
    }

    /// The environment file handed to Compose.
    #[must_use]
    pub fn env_file(&self) -> PathBuf {
        self.config.join(".env")
    }

    /// The change journal, so a write can be undone.
    #[must_use]
    pub fn journal(&self) -> PathBuf {
        self.config.join(JOURNAL)
    }

    /// The key a journal an earlier release wrote sealed its credentials under, beside the
    /// journal itself.
    ///
    /// Named here as well as derived there, for the reason the update check's memory is:
    /// both readers of the journal are handed a path to it rather than this layout, so
    /// the formula lives beside the file it opens — and a restore that took the records
    /// and left this behind is a restore that can no longer read them.
    #[must_use]
    pub fn journal_key(&self) -> PathBuf {
        self.journal().with_file_name(crate::journal::KEY_FILE)
    }

    /// What left this machine, so the operator can check what was sent rather than
    /// only what the enumeration says would be.
    #[must_use]
    pub fn outbound(&self) -> PathBuf {
        self.config.join("outbound.log")
    }

    /// The setup wizard's saved progress, so quitting mid-setup resumes rather
    /// than restarts. The one thing setup writes before the operator confirms.
    #[must_use]
    pub fn setup_progress(&self) -> PathBuf {
        self.config.join("setup-progress.json")
    }

    /// The expected-state baseline: what seeding last wrote into each service, so a
    /// later run can tell an operator's edit from lemonfiber's own value. Unlike the
    /// journal it persists across runs — it is the only memory of what was written.
    #[must_use]
    pub fn baseline(&self) -> PathBuf {
        self.config.join(BASELINE)
    }

    /// The last entry of the request gate's record a diagnosis read, so the next one
    /// reports only what came after. Kept with configuration because it records what
    /// this operator has been shown: a restore that lost it would show them every
    /// refusal and removal the record still holds again, as though each were new.
    #[must_use]
    pub fn gate_read(&self) -> PathBuf {
        self.config.join(GATE_READ)
    }

    /// Where the words this operator has gone and found out about are kept.
    ///
    /// Beside the settings rather than beside the stack, for the same reason the
    /// baseline is: two projects sharing one stack directory are two installations,
    /// and what one operator has been told is not what the other has.
    #[must_use]
    pub fn acknowledged(&self) -> PathBuf {
        self.config.join("acknowledged.json")
    }

    /// The operator's notification choice: which appetite is in force, and the
    /// individual events they set apart from it. Kept with configuration for the
    /// same reasons the quality choice is — a backup carries it, and a later run
    /// respects the answer rather than falling back to the quiet default.
    #[must_use]
    pub fn notifications(&self) -> PathBuf {
        self.config.join(NOTIFICATIONS)
    }

    /// The monitors lemonfiber provisioned in the outside watcher: the id the watcher
    /// answered for each tag, what each was asked to watch, and what it watches instead
    /// where it could not.
    ///
    /// Kept with configuration because it is the only pairing of a monitor with what it
    /// covers: a monitor is never paired by its name or its target, so a record lost is
    /// every monitor lemonfiber made read as one it did not.
    #[must_use]
    pub fn watcher(&self) -> PathBuf {
        self.config.join(WATCHER)
    }

    /// What the household declared about its line: the limits, the hours, the cap,
    /// and what the line has been seen to carry. Kept with configuration for the
    /// same reasons the quality choice is, and for one of its own — the measured
    /// capacity is learned by watching over weeks, so a restore that lost it would
    /// leave every share resolving to nothing until the stack had watched again.
    #[must_use]
    pub fn bandwidth(&self) -> PathBuf {
        self.config.join(BANDWIDTH)
    }

    /// The choices the operator answered whose cost was stated to them once —
    /// running with no VPN, or with a provider that forwards no port. Kept with
    /// configuration because it records a decision, and a backup that restored the
    /// stack without it would put every settled question again.
    #[must_use]
    pub fn accepted(&self) -> PathBuf {
        self.config.join(ACCEPTED)
    }

    /// Every host the core fetched a music or book cover from, for the account of what
    /// leaves this machine.
    #[must_use]
    pub fn cover_hosts(&self) -> PathBuf {
        self.config.join(COVER_HOSTS)
    }

    /// The code of each cause a member's search or ask was not working for, with how many
    /// times and when last, for the doctor to name.
    #[must_use]
    pub fn asking_faults(&self) -> PathBuf {
        self.config.join(ASKING_FAULTS)
    }

    /// The port the egress guard last forwarded, which every torrent client was set to.
    #[must_use]
    pub fn forwarded(&self) -> PathBuf {
        self.config.join(FORWARDED)
    }

    /// Each unhealthy download's strikes, what the latest look at the queue found, and
    /// the newest healing runs.
    #[must_use]
    pub fn healing(&self) -> PathBuf {
        self.config.join(HEALING)
    }

    /// What the operator has been told, and what is still owed them.
    #[must_use]
    pub fn outbox(&self) -> PathBuf {
        self.config.join(OUTBOX)
    }

    /// Which containers lemonfiber stopped itself.
    #[must_use]
    pub fn halted(&self) -> PathBuf {
        self.config.join(HALTED)
    }

    /// The public halves of the keys a phone proves the operator with.
    #[must_use]
    pub fn device_keys(&self) -> PathBuf {
        self.config.join(DEVICE_KEYS)
    }

    /// The authenticator metadata the operator imported, as it was downloaded.
    #[must_use]
    pub fn device_key_metadata(&self) -> PathBuf {
        self.config.join(DEVICE_KEY_METADATA)
    }

    /// The phones that asked to be woken, with the `WebPush` secret each is encrypted to.
    #[must_use]
    pub fn push_endpoints(&self) -> PathBuf {
        self.config.join(PUSH_ENDPOINTS)
    }

    /// The keys other programs reach the web surface with, as digests.
    #[must_use]
    pub fn keys(&self) -> PathBuf {
        self.config.join(KEYS)
    }

    /// When each of those keys was last used.
    #[must_use]
    pub fn keys_used(&self) -> PathBuf {
        self.config.join(KEYS_USED)
    }

    /// Whose asking was taken away while the disk had no room.
    #[must_use]
    pub fn held_back(&self) -> PathBuf {
        self.config.join(HELD_BACK)
    }

    /// Every repair lemonfiber carried out, and what each came to.
    #[must_use]
    pub fn repairs(&self) -> PathBuf {
        self.config.join(REPAIRS)
    }

    /// The last day each member's client spoke to the media server.
    #[must_use]
    pub fn grants(&self) -> PathBuf {
        self.config.join(GRANTS)
    }

    /// Each live stream the core opened for a member, until it is closed.
    #[must_use]
    pub fn tuned(&self) -> PathBuf {
        self.config.join(TUNED)
    }

    /// What is wrong, since when, and whether the operator was told.
    #[must_use]
    pub fn conditions(&self) -> PathBuf {
        self.config.join(CONDITIONS)
    }

    /// Every answer an installed plugin's adapter gave outside its contract.
    #[must_use]
    pub fn nonconforming(&self) -> PathBuf {
        self.config.join(NONCONFORMING)
    }

    /// What each installed plugin is run with again: its manifest and its run proofs' starting files.
    #[must_use]
    pub fn plugin_starting(&self) -> PathBuf {
        self.config.join(STARTING_KEPT)
    }

    /// What each installed plugin's run proofs last came to.
    #[must_use]
    pub fn run_verdicts(&self) -> PathBuf {
        self.config.join(RUN_VERDICTS)
    }

    /// The newest plugin catalogue index this machine verified.
    #[must_use]
    pub fn catalogue(&self) -> PathBuf {
        self.config.join(CATALOGUE)
    }

    /// When the release list was last asked which version of lemonfiber is newest,
    /// how the last few of those went, and what the last one read.
    ///
    /// Kept with configuration rather than beside the stack, and it is the one record
    /// here whose worth is in *not* being regenerated: what it holds is a machine
    /// having tried and got nothing back, several times over, and a restore that
    /// threw that away would put a laptop with no route out straight back to asking.
    #[must_use]
    pub fn updates(&self) -> PathBuf {
        self.config.join(UPDATES)
    }

    /// The password the web surface asks for, as the verifier that proves it.
    ///
    /// Kept with configuration rather than beside the stack, for the reason the
    /// baseline is: two projects sharing one stack directory are two installations,
    /// and who may open one of them is not who may open the other. A backup carries
    /// it, which is what an operator restoring onto a new machine wants — a restore
    /// that silently dropped the password would put a surface back with nothing in
    /// front of it.
    #[must_use]
    pub fn admission(&self) -> PathBuf {
        self.config.join("admission.json")
    }

    /// What pairing a phone with this stack rests on: the certificate the web surface
    /// presents, the stack's own identifier, and how the surface was last served.
    ///
    /// Kept with configuration rather than beside the stack, for the reason the password
    /// is: a backup carries it, and a restore that dropped the certificate or the
    /// identifier would leave every paired phone refusing a machine it had been told was
    /// this one.
    #[must_use]
    pub fn companion(&self) -> PathBuf {
        self.config.join("companion")
    }

    /// What is installed of somebody else's, and what installing each decided.
    ///
    /// Kept with configuration rather than beside the stack, and it is the record
    /// here with the least tolerance for being lost: every other one holds an answer
    /// that can be given again, and this one is the only memory that a stranger's
    /// service is on this machine at all. A restore that dropped it would leave every
    /// value a plugin set orphaned with nothing to name the owner, and a reading of
    /// what is installed confidently answering *nothing*.
    #[must_use]
    pub fn plugins(&self) -> PathBuf {
        self.config.join(PLUGINS)
    }

    /// The settings the operator recorded, by name.
    #[must_use]
    pub fn settings(&self) -> PathBuf {
        self.config.join(SETTINGS)
    }

    /// The secrets lemonfiber holds, by name.
    #[must_use]
    pub fn secrets(&self) -> PathBuf {
        self.config.join(SECRETS)
    }

    /// The directory each service's own secrets file is written in.
    #[must_use]
    pub fn secrets_files(&self) -> PathBuf {
        self.config.join(SECRETS_FILES)
    }

    /// The materialised stack: the project and every service's starting files, written
    /// where Compose reads them.
    #[must_use]
    pub fn stack(&self) -> PathBuf {
        self.data.join("stack")
    }

    /// Where a command this machine keeps running writes what it would otherwise
    /// have said on a terminal.
    ///
    /// Under the data directory rather than beside the settings, because it is
    /// regenerated output rather than something a backup should carry — and a
    /// month of a clock's words is not a thing to restore onto another machine.
    #[must_use]
    pub fn hosted(&self) -> PathBuf {
        self.data.join("hosted")
    }

    /// The record of what lemonfiber last wrote to the stack directory — a checksum
    /// per file, so a later run tells an operator's edit from a version it has not
    /// upgraded yet. Kept with configuration, not beside the stack it describes: it
    /// is the memory of what was written, which losing would let an edit be
    /// overwritten, so it belongs with what a backup keeps.
    #[must_use]
    pub fn materialised(&self) -> PathBuf {
        self.config.join(MATERIALISED)
    }

    /// The baseline the storage check records, to notice when hardlinks stop
    /// working. Regenerable — losing it costs one run's history, nothing more.
    #[must_use]
    pub fn storage_state(&self) -> PathBuf {
        self.data.join("storage-state.json")
    }

    /// The per-service configuration directories the containers mount.
    #[must_use]
    pub fn service_config(&self) -> PathBuf {
        self.data.join("config")
    }

    /// Where the record of viewing is kept: a file a day, and what the recorder keeps of
    /// itself.
    #[must_use]
    pub fn playback(&self) -> PathBuf {
        self.data.join("playback")
    }

    /// Where library cleanup keeps the plans drawn, what the last apply came to and its
    /// last proof.
    #[must_use]
    pub fn cleanup(&self) -> PathBuf {
        self.data.join("cleanup")
    }

    /// Where backup archives are written.
    #[must_use]
    pub fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }

    /// Where the backup or restore running now keeps its reading, and the lock that says it
    /// is still running. Outside every tree a capture takes and a restore replaces.
    #[must_use]
    pub fn copying(&self) -> PathBuf {
        self.data.join("copying")
    }
}

mod filing;
mod household;
mod machine;
mod notifying;
mod wiring;

#[cfg(test)]
mod tests;
