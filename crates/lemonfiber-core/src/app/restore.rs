//! Restoring a configuration from a backup archive.
//!
//! A restore that fails part-way is worse than one that refuses to start, so
//! everything that can be decided is decided before a single file is overwritten:
//! the archive's manifest is read and its contents are the thing an operator is
//! shown ([`inspect`]), an archive from a newer lemonfiber or in a format this
//! build cannot read is refused outright, one whose members would escape the tree
//! they unpack into is refused, and a restore onto a different data root than the
//! archive was taken against is held until the operator accepts re-pointing rather
//! than silently recreating paths that lead nowhere.
//!
//! Only once all of that passes is the archive unpacked, beside what it replaces, and then
//! all of it put in place by renames or none. The services whose state is replaced must be
//! stopped first, and the inter-service wiring reconciled by a seed afterwards.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::archive::{Archiving, Reader};
use crate::backup::run::Named;
use crate::backup::{
    self, releases, Compatibility, Crossing, Manifest, Release, Relocation, Scope, SCHEMA,
};
use crate::error::Problem;
use crate::model::{HouseholdForetold, HouseholdRestored, KeepsFirst, KeptFirst, Unbacked};

use super::{engine, Ctx};

pub use super::plugins::aside::SetAside;

pub(crate) mod awaiting;
mod consent;
mod copy;
mod forgetting;
pub(crate) mod household;
mod keeping;
pub use household::REFUSALS as CHOICE_REFUSALS;
mod landing;
mod location;
mod naming;
pub(crate) mod owing;
mod refusals;
mod refused;
mod reviving;
mod settled;
mod whole;
mod withheld;

pub use consent::Consent;
pub use copy::Earlier;
pub use location::DataLocation;
pub use reviving::Again;
pub use settled::{Became, CoreKeySettled};

pub use super::hosting::renewing::Outdated;
pub use super::project::Stranded;
pub(crate) use whole::mended;
pub use withheld::{Differs, Kind as ReturnKind, Named as Returned, Outcome, Returning, Was};

use landing::{put_back, Asked};
use refusals::{
    corrupt, incompatible, newer_data, not_kept_here, not_ours, nowhere, too_new, unsafe_paths,
};

/// What a restore is called where it holds the stack, and where it is refused.
const RESTORE: &str = "restore";

/// What a restore would do, shown before anything is overwritten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Preview {
    /// The archive's own account of itself — its scope, version and contents.
    pub manifest: Manifest,
    /// Whether the archive is old enough that a compatibility warning applies.
    pub downgrade: bool,
    /// The data-root difference, where the archive was taken against another one.
    pub relocation: Option<Relocation>,
    /// That the files of the one service it puts back are of another release than the one that
    /// is to read them, or that this is not known.
    pub crossing: Option<Crossing>,
    /// The backup this restore first makes of what it replaces. Absent where nothing is there to
    /// keep, or where it cannot be made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps_first: Option<KeepsFirst>,
    /// Why that backup cannot be made, where it cannot: the restore then goes on only where that
    /// is agreed to by an answer of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unbacked: Option<Unbacked>,
    /// Each kind of thing of lemonfiber's own in which the backup differs from what stands today,
    /// or in which that cannot be told, and whether it stays out or comes back: none where
    /// nothing differs, and none of a backup of one service, which holds none of it.
    pub returns: Vec<Returning>,
    /// How this restore will tell who left the household since the backup was made, where it
    /// brings its accounts back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household: Option<HouseholdForetold>,
    /// What this listing is, so consent given for it can name which listing it read.
    ///
    /// Carried on every listing rather than only on the ones that would re-point
    /// something: a surface that has to look for it is a surface that can fail to
    /// find it, and a restore that would overwrite the same configuration in place
    /// is still one somebody may agree to.
    pub agreement: String,
}

/// What a restore did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreReport")]
pub struct Report {
    /// What was restored.
    pub scope: Scope,
    /// The lemonfiber version the archive was written by.
    pub from_version: String,
    /// The data root that was re-pointed, where the restore accepted one.
    pub relocated: Option<Relocation>,
    /// Each key an operator made for a program that opens what it opened again, where this
    /// machine kept no record to tell whether it was revoked since; empty where it did, since
    /// every key revoked before the restore is revoked after it.
    pub keys_again: Vec<Again>,
    /// Each claim the backup held uncollected, by name: the restore revoked it, since it may have
    /// been collected since, and its program needs a new one where it has no key.
    pub claims_revoked: Vec<String>,
    /// What each plugin update that was cut off before a restore of everything kept, moved out
    /// of the way.
    pub set_aside: Vec<SetAside>,
    /// Each file of a service that ran with the rights of its owner or group, and does not any
    /// more: no restore gives those back.
    pub raised: Vec<Named>,
    /// What a restore that was cut off earlier had replaced where nobody can say whether it was
    /// done. Nobody deletes it but the operator.
    pub earlier: Vec<Earlier>,
    /// What this restore replaced and could not delete, which the next one tries again.
    pub undeleted: Vec<PathBuf>,
    /// Each command this machine keeps running that was started again once lemonfiber's own
    /// settings were put back, by name.
    pub restarted: Vec<String>,
    /// Each command that goes on with the settings and the certificate it started with, once
    /// lemonfiber's own were put back: the web console, where one runs, and each hosted command
    /// that could not be started again.
    pub outdated: Vec<Outdated>,
    /// Each service whose own files came back as another user's than it runs as, or as whose
    /// could not be read: such a service cannot use them.
    pub stranded: Vec<Stranded>,
    /// The commands that give those files to the user each service runs as, to type in this
    /// order before the stack is started.
    pub give_back: Vec<String>,
    /// What became of the keys the core made its services: each dropped where lemonfiber's own
    /// configuration was put back, and each a service restored alone came back with that was
    /// replaced since, or of which that cannot be told.
    pub core_keys: Vec<CoreKeySettled>,
    /// Why `core_keys` may leave some out, where it may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_keys_unread: Option<String>,
    /// The backup made first of what this restore replaced. Absent where nothing was there to
    /// keep, or where it went on without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_first: Option<KeptFirst>,
    /// Whether it went on without that backup, so nothing leads back.
    pub nothing_leads_back: bool,
    /// What it came to for the people in the household's accounts, where it brought any back.
    #[serde(flatten)]
    pub household: HouseholdRestored,
}

/// Which archive a restore is from.
///
/// Two ways of naming one, because two surfaces name one differently and neither
/// naming is the other's. An operator at a shell has a filesystem in front of them
/// and points at any file on it. A browser has no filesystem in front of it at all:
/// it asks by name for one of the backups this machine took, and the name is
/// resolved beneath the backups directory and nowhere else — so a name that climbs
/// out of it names nothing rather than reaching what it climbed to.
///
/// The distinction is carried in the command rather than settled by whoever builds
/// one, because a surface that could hand over a path is a surface that could hand
/// over any path, and the server runs as the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// One of the backups this machine took, by the name it was written under.
    Named(String),
    /// Any archive on this host, at the path it was given.
    At(PathBuf),
}

/// What a restore said: what it would overwrite, and whether it did.
///
/// The listing is present either way, and that is the point of the shape. It is not
/// a separate request a surface may or may not make — it is the half of a restore
/// that happens before anything is overwritten, so every answer carries it and an
/// answer that overwrote nothing is one whose `done` is absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Restoration {
    /// What the archive holds and what restoring it would come to, read before
    /// anything was touched.
    pub would: Preview,
    /// The data location the restored settings name, and whether it is there. Absent where
    /// the archive holds no settings or names none.
    pub data_location: Option<DataLocation>,
    /// What was put back, or nothing where nothing was.
    pub done: Option<Report>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

/// Carry out a restore, or say what one would overwrite.
///
/// Given no yes, it verifies the archive and answers with its contents, having
/// changed nothing — which is the listing an operator is owed before a restore, and
/// is the command's own answer rather than a surface's rendering of one. Given one,
/// it verifies again, proves the yes was for the listing that stands now, proves the
/// stack is stopped, unpacks, and points the restored settings at this machine's
/// data root where a re-point was accepted.
///
/// No key taken away since the backup opens anything after it: each key made for a program that
/// was revoked before the restore is revoked after it, and the keys the core made its services
/// are dropped, corrected in the staged copy before anything is overwritten.
///
/// Every device key is revoked once the unpacking has moved anything over what it
/// restores, whether it then lands or fails part-way; a restore refused before that
/// revokes none.
///
/// The fork is inside the command for the reason the reset's is: a gate in front of
/// it would be a gate each surface kept for itself, and a surface that kept none
/// would restore over a configuration nobody had seen.
///
/// # Errors
///
/// Returns a [`Problem`] where this run has nowhere it keeps archives, where a name
/// names none of them, where the yes was given for a listing that has since moved
/// on, where the stack is not confirmed stopped, where an update of a plugin that was cut off
/// cannot be settled before a restore of less than everything, or what it kept be moved away
/// after one of everything, where the restored settings could not be re-pointed, where the device keys could not be revoked, or for any reason
/// [`inspect`] gives.
pub async fn run(
    ctx: &Ctx,
    archive: &Kept,
    repoint: bool,
    (consent, without_backup): (&Consent, Option<&str>),
) -> Result<Restoration, Box<Problem>> {
    let archives = ctx.archives.as_ref().ok_or_else(|| Box::new(nowhere()))?;
    let path = match archive {
        Kept::At(path) => path.clone(),
        Kept::Named(name) => {
            kept(&archives.paths.backups(), name).ok_or_else(|| Box::new(not_kept_here(name)))?
        }
    };
    let current_root = ctx.settings.data_root.clone().unwrap_or_default();
    let vault = archives.vault.as_ref();

    let would = inspect(
        &path,
        env!("CARGO_PKG_VERSION"),
        SCHEMA,
        &current_root,
        &releases::running(ctx),
        vault,
    )
    .await?;
    naming::known(ctx, &would.manifest.scope)?;
    let would = compared(ctx, archives, would, &path).await?;
    let services = put_back_of(ctx, archives, &would.manifest.scope);
    let first = keeping::foretold(ctx, &path, &would.manifest.scope, &services).await;
    let would = would.first(first);
    let data_location = location::located(ctx, &would).await;
    if !consent.overwrites() {
        return Ok(Restoration {
            would,
            data_location,
            done: None,
            rehearsed: false,
        });
    }
    // Before anything is stopped, let alone overwritten: a yes given for a listing
    // this run no longer offers costs nothing to refuse here, and would cost the
    // operator a stack that was taken down for a restore they did not agree to.
    consent.held(&would)?;

    let claim = engine::claimed(ctx, RESTORE).await?;
    let is_whole = would.manifest.scope == Scope::WholeStack;
    let asked = Asked {
        archive: &path,
        version: env!("CARGO_PKG_VERSION"),
        schema: SCHEMA,
        root: &current_root,
        repoint,
        without_backup,
    };
    let put_back = put_back(ctx, &claim, archives, &asked, is_whole).await;
    engine::released(claim).await;
    let report = put_back?;
    Ok(Restoration {
        rehearsed: false,
        would,
        data_location,
        done: Some(report),
    })
}

/// `would` with what the archive at `path` holds of lemonfiber's own compared with what stands
/// today, where it holds the whole stack, and with how who left the household will be told.
///
/// # Errors
///
/// Returns the refusal where the archive cannot be read.
async fn compared(
    ctx: &Ctx,
    archives: &Archiving,
    would: Preview,
    path: &Path,
) -> Result<Preview, Box<Problem>> {
    let made = would.manifest.created_at;
    if would.manifest.scope != Scope::WholeStack {
        let household = household::foretold(ctx, &would.manifest.scope, None, made);
        return Ok(would.naming(Vec::new(), household));
    }
    let read = withheld::archived(archives.vault.opening(path)).await;
    let then = read.map_err(|fault| Box::new(corrupt(&fault)))?;
    let config = archives.paths.config_dir();
    let returns = withheld::returning(config, &then, ctx.stamp());
    let installed = then.get(crate::config::paths::PLUGINS).map(Vec::as_slice);
    let household = household::foretold(ctx, &would.manifest.scope, installed, made);
    Ok(would.naming(returns, household))
}

/// The archive one name reaches beneath the backups directory, or nothing where it
/// names anything else.
///
/// One file in that directory and not a tree under it: an archive is written there
/// and nowhere below it, so a name with a directory in it names somewhere lemonfiber
/// never wrote.
fn kept(dir: &Path, name: &str) -> Option<PathBuf> {
    Some(dir.join(crate::within::one_file(name)?))
}

/// Read and verify an archive, returning what a restore from it would do — without
/// touching anything on disk.
///
/// This is the check that runs before any overwrite: the manifest is read (a
/// corrupt archive fails here), an archive from a newer lemonfiber or an
/// unreadable format is refused, and one whose members would traverse out of their
/// area is refused. A restore onto a different data root is not refused here — it
/// is reported, for the operator to accept or decline.
///
/// # Errors
///
/// Returns a [`Problem`] where the archive cannot be read, was written by a newer
/// lemonfiber, is in an unrestorable format, holds an escaping member, or holds the files of a
/// service at a later release than `running` says this machine has of it.
pub async fn inspect(
    archive: &Path,
    current_version: &str,
    current_schema: u32,
    current_root: &Path,
    running: &[Release],
    reader: &dyn Reader,
) -> Result<Preview, Box<Problem>> {
    let manifest = reader
        .read_manifest(archive)
        .await
        .map_err(|fault| Box::new(corrupt(&fault)))?;

    let escaping = manifest.escapes();
    if !escaping.is_empty() {
        return Err(Box::new(unsafe_paths(&escaping)));
    }

    let downgrade = match Compatibility::assess(&manifest, current_version, current_schema) {
        Compatibility::Compatible => false,
        Compatibility::Downgrade { .. } => true,
        Compatibility::TooNew { archive, current } => {
            return Err(Box::new(too_new(&archive, &current)))
        }
        Compatibility::Incompatible { detail } => {
            return Err(Box::new(incompatible(&manifest.product_version, &detail)))
        }
        Compatibility::NotOurs { project, paths } => {
            return Err(Box::new(not_ours(&project, &paths)))
        }
    };

    let crossing = match &manifest.scope {
        Scope::Service { name } => match releases::standing(name, &manifest.releases, running) {
            releases::Standing::Same => None,
            releases::Standing::Crosses(crossing) => Some(crossing),
            releases::Standing::Newer(was, now) => return Err(Box::new(newer_data(was, now))),
        },
        Scope::WholeStack | Scope::Existing { .. } => None,
    };
    let relocation = backup::relocation(&manifest, current_root);
    Ok(listing(manifest, downgrade, relocation, crossing))
}

/// One listing, naming itself.
///
/// With [`Preview::naming`] and [`Preview::first`] the one way a [`Preview`] is built, so that the
/// name and the words it is over cannot come apart: a listing assembled anywhere else could carry a
/// name for a different reading of the same archive, and a consent checked against that would be
/// checked against nothing.
fn listing(
    manifest: Manifest,
    downgrade: bool,
    relocation: Option<Relocation>,
    crossing: Option<Crossing>,
) -> Preview {
    let agreement = agreement(&manifest, downgrade, relocation.as_ref(), crossing.as_ref());
    Preview {
        manifest,
        downgrade,
        relocation,
        crossing,
        keeps_first: None,
        unbacked: None,
        returns: Vec::new(),
        household: None,
        agreement,
    }
}

/// Each service whose files a restore of `scope` replaces.
fn put_back_of(ctx: &Ctx, archives: &Archiving, scope: &Scope) -> Vec<String> {
    match scope {
        Scope::Service { name } => vec![name.clone()],
        Scope::WholeStack => backup::Grounds::of(ctx, &archives.paths)
            .standing()
            .into_iter()
            .collect(),
        Scope::Existing { .. } => Vec::new(),
    }
}

impl Preview {
    /// The same listing, with what `first` says is done before anything is replaced, naming itself
    /// anew.
    fn first(mut self, first: keeping::Foretold) -> Self {
        let kept = first.keeps_first.as_ref();
        let protects = kept.and_then(|kept| kept.protects.as_deref());
        let unbacked = first.unbacked.as_ref();
        self.agreement = crate::agreement::over(&[
            &self.agreement,
            if kept.is_some() { "backs up first" } else { "" },
            protects.unwrap_or_default(),
            unbacked.map_or("", |unbacked| &unbacked.agreement),
        ]);
        Self {
            keeps_first: first.keeps_first,
            unbacked: first.unbacked,
            ..self
        }
    }

    /// The same listing, with what `returns` says of lemonfiber's own files and `household` of
    /// who is kept out, naming itself anew.
    fn naming(mut self, returns: Vec<Returning>, household: Option<HouseholdForetold>) -> Self {
        let mut words: Vec<String> = returns.iter().flat_map(Returning::words).collect();
        if let Some(household) = &household {
            words.push(format!("{:?}", household.kept_out));
            words.extend(household.noted.clone());
            let told = [&household.administrator, &household.untried];
            words.extend(told.into_iter().flatten().cloned());
        }
        if !words.is_empty() {
            let words = words.iter().map(String::as_str);
            let words: Vec<&str> = std::iter::once(self.agreement.as_str())
                .chain(words)
                .collect();
            self.agreement = crate::agreement::over(&words);
        }
        Self {
            returns,
            household,
            ..self
        }
    }
}

/// What a listing was, in a form the consent given for it can name it by.
///
/// Every word an operator reads before agreeing: what the archive covers, what
/// wrote it and when, whether it carries credentials, what is inside it, whether
/// restoring it is a step backwards, and the data root it would be re-pointed from
/// and to. Anything that would make the listing read differently makes this read
/// differently, so consent given for one listing cannot be spent on another.
///
/// The re-point is the half that moves without the archive moving. It is derived
/// each time from this machine's own settings, so two runs over the very same file
/// list two different restores where the data root changed in between — which is
/// the substitution an operator has no way to notice afterwards, because what comes
/// back with a finished restore is the second listing.
fn agreement(
    manifest: &Manifest,
    downgrade: bool,
    relocation: Option<&Relocation>,
    crossing: Option<&Crossing>,
) -> String {
    let created = manifest.created_at.to_string();
    let mut words: Vec<&str> = Vec::new();
    match &manifest.scope {
        Scope::WholeStack => words.push("the whole stack"),
        Scope::Service { name } => {
            words.push("one service");
            words.push(name);
        }
        Scope::Existing { project, trees } => {
            words.push("a setup lemonfiber does not manage");
            words.push(project);
            for tree in trees {
                words.push(&tree.host_path);
            }
        }
    }
    words.push(&manifest.product_version);
    words.push(&created);
    words.push(if manifest.sensitive {
        "sensitive"
    } else {
        "ordinary"
    });
    for member in &manifest.members {
        words.push(&member.label);
        words.push(&member.archive_path);
    }
    words.push(if downgrade { "a downgrade" } else { "current" });
    if let Some(relocation) = relocation {
        words.push(&relocation.was);
        words.push(&relocation.now);
    }
    if let Some(crossing) = crossing {
        words.push(crossing.was.as_deref().unwrap_or("of no known release"));
        words.push(
            crossing
                .now
                .as_deref()
                .unwrap_or("read by no known release"),
        );
        words.push(if crossing.is_older {
            "earlier"
        } else {
            "another"
        });
    }
    crate::agreement::over(&words)
}

#[cfg(test)]
mod tests;
