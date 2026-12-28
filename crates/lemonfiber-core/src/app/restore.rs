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
//! Only once all of that passes does [`restore`] unpack the archive back over the
//! install layout. The services whose state is replaced must be stopped first, and
//! the inter-service wiring reconciled by a seed afterwards; both wrap this the way
//! quiescing wraps a capture, so this stays the decide-and-replace core they drive.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::archive::{Archiving, Reader};
use crate::backup::run::spared;
use crate::backup::{self, Compatibility, Grounds, Manifest, Relocation, Scope, SCHEMA};
use crate::config::{self, store};
use crate::copying::{Meter, Starting, What};
use crate::error::{Diagnose as _, Problem};

use super::plugins::aside::{mended_under, overtaken, still_kept};
use super::{engine, quiesced, Ctx};

pub use super::plugins::aside::SetAside;

mod consent;
mod forgetting;
mod location;
mod naming;
mod refusals;
mod refused;
mod reviving;

use crate::error::codes::restore::STILL_RUNNING;
pub use consent::Consent;
pub use location::DataLocation;
pub use reviving::Again;

use refusals::{
    corrupt, incompatible, needs_repoint, not_kept_here, not_ours, not_repointed, nowhere, too_new,
    unsafe_paths,
};
use refused::{unlanded, Refused};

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
    /// Whether the keys the core made its services were dropped, so none tells it what happened
    /// and its numbers are not drawn until a seed makes them others.
    pub reseeding: bool,
    /// What each plugin update that was cut off before a restore of everything kept, moved out
    /// of the way.
    pub set_aside: Vec<SetAside>,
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
/// [`inspect`] and [`restore`] give.
pub async fn run(
    ctx: &Ctx,
    archive: &Kept,
    repoint: bool,
    consent: &Consent,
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
        vault,
    )
    .await?;
    naming::known(ctx, &would.manifest.scope)?;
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
    let whole = would.manifest.scope == Scope::WholeStack;
    let from = (path.as_path(), current_root.as_path());
    let put_back = put_back(ctx, &claim, archives, from, (repoint, whole)).await;
    engine::released(claim).await;
    let report = put_back?;
    Ok(Restoration {
        rehearsed: false,
        would,
        data_location,
        done: Some(report),
    })
}

/// The archive at `path` put back with the stack held, and every device key revoked once
/// anything was overwritten.
///
/// Where it holds the `whole` stack, an update of a plugin that was cut off is not settled
/// first: once the archive has landed the machine is the backup's, and what that update kept
/// is moved out of the way. Any other archive waits for that update to be settled.
async fn put_back(
    ctx: &Ctx,
    claim: &engine::Claim,
    archives: &Archiving,
    (path, current_root): (&Path, &Path),
    (repoint, whole): (bool, bool),
) -> Result<Report, Box<Problem>> {
    if !whole {
        mended_under(ctx, claim).await?;
    }
    quiesced::required(ctx, STILL_RUNNING, RESTORE).await?;
    let landed = match landed(ctx, archives, path, current_root, repoint).await {
        Err(refused) if !refused.overwrote => return Err(refused.problem),
        landed => landed,
    };
    let revoked = crate::device_keys::run::restored(ctx, archives.paths.config_dir()).await;
    let mut report = landed.map_err(|refused| still_kept(ctx, refused.problem))?;
    if whole {
        spared::settled(&archives.paths.backups());
        report.set_aside = overtaken(ctx)?;
    }
    revoked?;
    Ok(report)
}

/// The archive at `path` unpacked over the files `archives` keeps, and the restored
/// settings re-pointed at this machine's data root where the operator agreed to it.
async fn landed(
    ctx: &Ctx,
    archives: &Archiving,
    path: &Path,
    current_root: &Path,
    repoint: bool,
) -> Result<Report, Refused> {
    let report = restored(
        path,
        archives,
        env!("CARGO_PKG_VERSION"),
        SCHEMA,
        current_root,
        repoint,
        ctx,
    )
    .await?;

    // The restored settings still name the data root the backup was taken with,
    // which is not on this machine; this is the adjustment the re-point offered,
    // applied now that the files are in place.
    if let Some(relocation) = &report.relocated {
        store::set(
            &archives.paths.env_file(),
            config::DATA_ROOT_KEY,
            &relocation.now,
        )
        .map_err(|failure| {
            Refused::overwriting(Box::new(not_repointed(&failure.problem())), &report)
        })?;
    }
    Ok(report)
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
/// lemonfiber, is in an unrestorable format, or holds an escaping member.
pub async fn inspect(
    archive: &Path,
    current_version: &str,
    current_schema: u32,
    current_root: &Path,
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
        Compatibility::Incompatible { detail } => return Err(Box::new(incompatible(&detail))),
        Compatibility::NotOurs { project, paths } => {
            return Err(Box::new(not_ours(&project, &paths)))
        }
    };

    let relocation = backup::relocation(&manifest, current_root);
    Ok(listing(manifest, downgrade, relocation))
}

/// One listing, naming itself.
///
/// The one way a [`Preview`] is built, so that the name and the words it is over
/// cannot come apart: a listing assembled anywhere else could carry a name for a
/// different reading of the same archive, and a consent checked against that would
/// be checked against nothing.
fn listing(manifest: Manifest, downgrade: bool, relocation: Option<Relocation>) -> Preview {
    let agreement = agreement(&manifest, downgrade, relocation.as_ref());
    Preview {
        manifest,
        downgrade,
        relocation,
        agreement,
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
fn agreement(manifest: &Manifest, downgrade: bool, relocation: Option<&Relocation>) -> String {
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
    crate::agreement::over(&words)
}

/// Restore a configuration from `archive`, unpacking it back over the install
/// layout once every check has passed.
///
/// Inspects first, so a corrupt, too-new, unrestorable or escaping archive is
/// refused before anything is overwritten. A restore onto a different data root
/// than the archive was taken against is refused unless `accept_relocation` says
/// the operator has agreed to re-point, so paths that lead nowhere are never
/// silently recreated. An accepted re-point is recorded in the report's
/// `relocated`; setting the restored configuration's data root to this machine's
/// from it is the surface's follow-through, alongside the seed. The services being
/// replaced must already be stopped, and a seed must follow to reconcile the
/// wiring; see the module note.
///
/// # Errors
///
/// A refusal of the archive's unpacking is [`UNSAFE`](crate::error::codes::restore::UNSAFE)
/// for an entry it would not write,
/// [`CONFIG_NOT_WRITTEN`](crate::error::codes::config::CONFIG_NOT_WRITTEN) for a fault raised
/// writing on this machine before anything was moved,
/// [`CORRUPT`](crate::error::codes::restore::CORRUPT) for one raised reading the archive,
/// and [`NOT_RESTORED`](crate::error::codes::restore::NOT_RESTORED) for one raised once
/// something was moved. Where nothing was moved, the record of who holds the services is
/// written back as it was before the forgetting, and a failure to write it back is
/// [`CLAIM_UNFORGOTTEN`](crate::error::codes::restore::CLAIM_UNFORGOTTEN).
///
/// Returns a [`Problem`] for any reason [`inspect`] would, for a needed re-point
/// the operator has not accepted, where lemonfiber's record of who holds the services it
/// puts back could not be read or updated, or where the archive could not be unpacked.
pub async fn restore(
    archive: &Path,
    archives: &Archiving,
    current_version: &str,
    current_schema: u32,
    current_root: &Path,
    accept_relocation: bool,
    ctx: &Ctx,
) -> Result<Report, Box<Problem>> {
    restored(
        archive,
        archives,
        current_version,
        current_schema,
        current_root,
        accept_relocation,
        ctx,
    )
    .await
    .map_err(|refused| refused.problem)
}

/// [`restore`], saying of a refusal whether anything had been moved over what it
/// restores by then.
async fn restored(
    archive: &Path,
    archives: &Archiving,
    current_version: &str,
    current_schema: u32,
    current_root: &Path,
    accept_relocation: bool,
    ctx: &Ctx,
) -> Result<Report, Refused> {
    let (paths, reader) = (&archives.paths, archives.vault.as_ref());
    let preview = inspect(
        archive,
        current_version,
        current_schema,
        current_root,
        reader,
    )
    .await?;

    if let Some(relocation) = &preview.relocation {
        if !accept_relocation {
            return Err(Box::new(needs_repoint(relocation)).into());
        }
    }

    naming::known(ctx, &preview.manifest.scope)?;
    let targets = backup::restored_areas(&Grounds::of(ctx, paths), &preview.manifest.scope);
    let (forgetting, forgot) = forgetting::forgetting(ctx, &preview.manifest.scope)?;
    let (standing, ready) = reviving::standing(ctx, paths, &targets, forgetting).await?;
    let meter = Starting::of(ctx).begin(
        What::Restore,
        preview.manifest.scope.clone(),
        0,
        preview.manifest.areas(),
    );
    let extracted = reader
        .extract_when(
            archive,
            &targets,
            Arc::clone(&meter) as Arc<dyn Meter>,
            ready,
        )
        .await;
    drop(meter);
    let overwrote = extracted
        .as_ref()
        .map_or_else(|fault| fault.committed, |()| true);
    let landed = match standing.filter(|_| overwrote) {
        Some(standing) => standing.landed(ctx, &paths.journal()).await,
        None => Ok(reviving::Landed::default()),
    };
    if let Some(refusal) = forgot.refusal() {
        return Err(Box::new(refusal).into());
    }
    extracted.map_err(|fault| unlanded(&fault, &forgot).keyed(&landed))?;
    let reviving::Landed {
        again,
        claims,
        reseeding,
        ..
    } = Refused::settled(landed)?;

    let Preview {
        manifest,
        relocation,
        ..
    } = preview;
    Ok(Report {
        scope: manifest.scope,
        from_version: manifest.product_version,
        relocated: relocation,
        keys_again: again,
        claims_revoked: claims,
        reseeding,
        set_aside: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
