//! Capturing a configuration to a backup archive.
//!
//! The decision of what a capture holds is [`crate::backup`]'s, and pure; this is
//! the executor that carries it out, driving the [`Archive`] port in the order a
//! safe capture needs: measure the room first and refuse where it would not fit,
//! then write, then prune the surplus. Retention is deliberately the last and
//! weakest step — a capture that succeeded is not undone because an old archive
//! would not delete.
//!
//! The services whose state is captured must be quiesced first; copying a live
//! `SQLite` database is the one thing a backup must never do silently. That
//! quiescing is the orchestration that wraps this, so [`capture`] is a building
//! block of a backup rather than a command run against a running stack.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::archive::{Archive, Archiving, Contents, Fault};
use crate::backup::{self, Grounds, Manifest, Pace, Plan, Retention, Scope};
use crate::copying::run::Recorder;
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::held::passage::passage;
use crate::instant::Instant;

use crate::app::engine::{self, Claim};
use crate::app::{quiesced, Ctx};
use crate::error::codes::backup::STILL_RUNNING;

/// What a capture is called where it holds the stack, and where it is refused.
const BACKUP: &str = "backup";

/// Bytes kept free beyond the estimate, so a capture never spends the last of the
/// disk it exists to protect.
const HEADROOM: u64 = 256 * 1024 * 1024;

/// How many backups of each scope are kept before the oldest are pruned.
///
/// Here rather than in a surface, because it is retention's policy and not one
/// surface's: a browser and a shell that kept different numbers
/// would prune each other's archives.
pub(crate) const KEEP: usize = 5;

/// What a capture does once its reckoning is done.
///
/// One value rather than two arguments, and the two belong together: both are about
/// what happens *after* the room is measured and the destination derived — the archive
/// written, and the surplus pruned behind it — and a run that only says what it would
/// take does neither of them. Named as a pair so the one call that takes it cannot be
/// given a retention without an answer to the other question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taking {
    /// How many archives of this scope to keep once one has been written.
    pub retention: Retention,
    /// Whether this run only says what it would capture, writing nothing.
    pub rehearsing: bool,
}

impl Taking {
    /// A capture keeping `retention`'s worth of archives, taken or only said.
    #[must_use]
    pub const fn of(retention: Retention, rehearsing: bool) -> Self {
        Self {
            retention,
            rehearsing,
        }
    }
}

/// What a capture produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "BackupReport")]
pub struct Report {
    /// Where the archive was written, or — on a run that only said what it would
    /// capture — where it would have gone.
    pub path: PathBuf,
    /// What the backup covers.
    pub scope: Scope,
    /// Whether it carries credentials, and so must be handled as sensitive.
    pub sensitive: bool,
    /// What the backup does not hold because no file of it was there to copy, each part as
    /// a listing names it. For a setup taken over, each is the host path it was looked for
    /// at.
    pub missing: Vec<String>,
    /// Each symbolic link, socket and other entry that is neither a file nor a directory, by
    /// service: a backup holds none.
    pub left_out: Vec<Named>,
    /// The access lists of the services' files, which a backup does not hold.
    pub access_lists: AccessLists,
    /// The older backups retention pruned, oldest first — or would prune.
    pub pruned: Vec<String>,
    /// What the capture moved, against what a capture is meant to stay inside.
    ///
    /// Read off the room check that already ran, so saying it costs nothing: the trees
    /// were walked to decide whether the archive would fit, and this is the same number
    /// put to a second use.
    pub pace: Pace,
    /// Whether this run only said what it would capture.
    ///
    /// A flag rather than a second shape, because every other field means the same
    /// thing either way: a capture is settled before it is written — the room is
    /// measured, the manifest described, the name and the path derived, and retention
    /// worked out — so what a rehearsal reports is what a real run would report, with
    /// the one write left out. What changes is the tense a surface says it in.
    pub rehearsed: bool,
}

/// What a capture is written down as: the version that makes it, when, and the data root it
/// is taken against.
#[derive(Debug, Clone, Copy)]
pub struct Stamp<'a> {
    /// The version of lemonfiber that makes it.
    pub product_version: &'a str,
    /// When it is taken.
    pub at: Instant,
    /// The data root it is taken against.
    pub data_root: &'a str,
}

impl<'a> Stamp<'a> {
    /// What this run of `ctx` writes down, against `data_root`.
    fn of(ctx: &Ctx, data_root: &'a str) -> Self {
        Self {
            product_version: env!("CARGO_PKG_VERSION"),
            at: ctx.stamp(),
            data_root,
        }
    }
}

/// Capture a configuration to a backup archive under `paths`, pruning older ones
/// beyond the retention count.
///
/// The room is measured before anything is written and the capture refused where
/// the estimate plus headroom would not fit, so an insufficient disk is caught
/// before the capture begins rather than part-way through it. The `manifest` the
/// [`crate::backup`] plan describes, stamped as `stamp` says, is written into the archive, marked
/// sensitive because it carries the operator's credentials. Retention runs last
/// and best-effort against the archives already there.
///
/// The services whose state this captures must already be quiesced; see the
/// module note.
///
/// A rehearsing [`Taking`] stops it one step short of the archive and nowhere else.
/// Everything a capture reports is settled before the write — the room is measured, the
/// manifest described, the name and destination derived, and retention worked out
/// against what is already there — so a rehearsal answers with the report a real run
/// would fill in and writes neither the archive nor the pruning it would have done.
/// Held here rather than at the caller because the one irreversible step is here, and a
/// caller trusted to stop before it is a caller that can be written without stopping.
///
/// # Errors
///
/// Returns a [`Problem`] where something the plan names could not be read, or is not there
/// though what has run keeps its files in it, where nothing it names holds a file to copy, where the room
/// could not be measured, where it would not fit, or where the archive could not be
/// written. A failure to list or prune
/// older archives is not one of these: the capture has succeeded by then.
pub(crate) async fn capture(
    archives: &Archiving,
    hands: &Hands<'_>,
    plan: Plan,
    stamp: Stamp<'_>,
    taking: Taking,
    starting: &Starting,
) -> Result<Report, Box<Problem>> {
    let (paths, archive) = (&archives.paths, archives.vault.as_ref());
    let scope = plan.scope.clone();
    let dir = paths.backups();

    let found = found(archive, hands, &plan).await?;
    if found.items.is_empty() && found.services.is_empty() {
        return Err(Box::new(nothing_to_keep(&scope)));
    }
    let access_lists = AccessLists::of(&found.services);
    let (services, left_out) = (found.services, found.apart);
    let served = services.iter().map(|one| one.served.clone()).collect();
    let (plan, missing) = plan.holding(found.items, served, &found.empty);

    let mut space = archive
        .space(&dir, &plan.items)
        .await
        .map_err(|fault| Box::new(not_measured(&fault)))?;
    space.needed = services
        .iter()
        .map(|one| one.measured.taken.bytes())
        .fold(space.needed, u64::saturating_add);
    if !space.fits(HEADROOM) {
        return Err(Box::new(no_room(space)));
    }

    let manifest = Manifest::describe(&plan, stamp.product_version, stamp.at, stamp.data_root);
    let name = archive_name(&scope, stamp.at);
    let dest = dir.join(&name);
    let pruned = if taking.rehearsing {
        surplus(&dir, taking.retention, &scope, &name, archive).await
    } else {
        let meter = starting.begin(What::Backup, scope.clone(), space.needed, plan.areas());
        swept(&dir);
        written(archive, hands, &dest, &manifest, plan, &services, meter).await?;
        prune(&dir, taking.retention, &scope, &name, archive).await
    };
    Ok(Report {
        path: dest,
        scope: manifest.scope,
        sensitive: manifest.sensitive,
        missing,
        left_out,
        access_lists,
        pruned,
        pace: Pace::of(space.needed),
        rehearsed: taking.rehearsing,
    })
}

/// Write the archive at `dest` with the items of `plan` and a copy of `services` as they were
/// weighed, the one read as this user and the other handed over by the engine meanwhile.
///
/// # Errors
///
/// Returns the refusal for an archive that could not be written, in the words of whichever of
/// the two failed first.
async fn written(
    archive: &dyn Archive,
    hands: &Hands<'_>,
    dest: &Path,
    manifest: &Manifest,
    plan: Plan,
    services: &[Weighed],
    meter: Arc<Recorder>,
) -> Result<(), Box<Problem>> {
    let (entrance, exit) = passage();
    let contents = Contents {
        items: plan.items,
        services: exit,
    };
    let told = || Arc::clone(&meter) as Arc<dyn Meter>;
    let (written, passed) = tokio::join!(
        archive.write(dest, manifest, contents, told()),
        hands.passed(services, dest, told(), entrance),
    );
    let fault = match (written, passed) {
        (Ok(()), _) => return Ok(()),
        (Err(_), Err(why)) if !is_unread(&why) => Fault::new(why.to_string()),
        (Err(fault), _) => fault,
    };
    Err(Box::new(not_written(&fault)))
}

/// Capture this run's configuration, refusing while anything may be writing to a
/// service database.
///
/// The whole of what a `backup` request comes to: prove the stack is stopped, work
/// out the scope from the one service named or the absence of one, and capture.
/// Every part of it that could differ between surfaces — the moment stamped into
/// the name, the data root recorded, how many archives are kept — is read from the
/// run rather than supplied, so two surfaces asking for a backup ask for the same
/// backup.
///
/// # Errors
///
/// Returns a [`Problem`] where the stack is not confirmed stopped, where this run
/// has nowhere it knows to keep an archive, or for any reason [`capture`] gives.
pub async fn backup(ctx: &Ctx, service: Option<String>) -> Result<Report, Box<Problem>> {
    let claim = engine::claimed(ctx, BACKUP).await?;
    let taken = within(ctx, &claim, service).await;
    engine::released(claim).await;
    taken
}

/// The same, for an operation that holds the stack already.
///
/// # Errors
///
/// What [`backup`] returns, but for the stack being held.
pub async fn within(
    ctx: &Ctx,
    claim: &Claim,
    service: Option<String>,
) -> Result<Report, Box<Problem>> {
    if quiesced::of(ctx, &ctx.settings.project).await == quiesced::Stack::Unknown {
        return Err(Box::new(unproven(ctx)));
    }
    quiesced::required(ctx, STILL_RUNNING, BACKUP).await?;
    behind(ctx, claim, service).await
}

/// Capture this run's configuration, for a caller that has already stopped the stack.
///
/// The whole of [`backup()`] except the proving, which is the one part a caller that did the
/// stopping itself has already done. A removal stops every service as its first step and
/// then destroys what cannot be made again; asking the engine a second time whether the
/// stack is down would be asking it about the stop this same run just performed, and on a
/// machine whose engine reports slowly that is a race rather than a check.
///
/// # Errors
///
/// Returns a [`Problem`] where this run has nowhere it knows to keep an archive, or for
/// any reason [`capture`] gives.
pub async fn behind(
    ctx: &Ctx,
    _claim: &Claim,
    service: Option<String>,
) -> Result<Report, Box<Problem>> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or_else(|| Box::new(nowhere_to_keep()))?;

    let scope = match service {
        Some(name) if lemonfiber_manifest::container::is_label(&name) => Scope::Service { name },
        Some(name) => return Err(Box::new(nothing_to_keep(&Scope::Service { name }))),
        None => Scope::WholeStack,
    };
    let data_root = data_root(ctx);

    let grounds = Grounds::of(ctx, &archives.paths);
    let known = known(ctx);
    let declared = rebuilt(&known);
    let known = known.into_iter().map(|(service, _)| service).collect();
    let started = started(ctx, &known)
        .await
        .ok_or_else(|| Box::new(unproven(ctx)))?;
    let plan =
        backup::plan(&grounds, &scope, &declared).proven_by(&grounds, &known, &declared, &started);
    let _ = ctx.seams.trees.swept(&ctx.settings.project).await;
    capture(
        archives,
        &Hands::of(ctx),
        plan,
        Stamp::of(ctx, &data_root),
        Taking::of(Retention::keeping(KEEP), ctx.dry_run),
        &Starting::of(ctx),
    )
    .await
}

/// Every path beneath a service's configuration directory `known` says it rebuilds, as the
/// service and the path.
fn rebuilt(known: &[(String, Vec<String>)]) -> Vec<(String, String)> {
    known
        .iter()
        .flat_map(|(service, paths)| paths.iter().map(|path| (service.clone(), path.clone())))
        .collect()
}

/// Every service of the stack and of every installed plugin, with each path beneath its
/// configuration directory its manifest says it rebuilds.
fn known(ctx: &Ctx) -> Vec<(String, Vec<String>)> {
    let stack: Vec<(String, Vec<String>)> = ctx
        .stack
        .checked_manifest(ctx.today())
        .map(|manifest| {
            manifest
                .services
                .into_iter()
                .map(|service| (service.id, service.rebuilt))
                .collect()
        })
        .unwrap_or_default();
    let installed: Vec<(String, Vec<String>)> = crate::app::plugins::read(ctx)
        .map(|register| {
            register
                .installed()
                .iter()
                .flat_map(|one| &one.services)
                .map(|placed| (placed.service.clone(), placed.fields.rebuilt.clone()))
                .collect()
        })
        .unwrap_or_default();
    stack.into_iter().chain(installed).collect()
}

/// The data root this machine is on, as the manifest records it.
///
/// Recorded even for a capture of somebody else's trees, because what it says is
/// where *this machine* kept its data when the archive was written — which is the
/// fact a later read needs, whatever the archive turned out to hold.
fn data_root(ctx: &Ctx) -> String {
    ctx.settings
        .data_root
        .as_deref()
        .map(Path::to_string_lossy)
        .unwrap_or_default()
        .into_owned()
}

/// Capture an existing setup's own configuration, at the host paths it keeps it in.
///
/// The capture taken before a takeover, and the only one whose sources come from
/// outside lemonfiber's layout. The survey found where that setup keeps its data,
/// and this copies exactly that — lemonfiber's own tree holds nothing worth
/// protecting until the takeover has happened, so capturing it would be a backup
/// that looked like one and protected nothing.
///
/// The project named is the one proved still. It is the existing setup's, not
/// lemonfiber's: those containers are the ones that might be mid-write to the
/// databases being copied, and lemonfiber's own project does not exist yet.
///
/// # Errors
///
/// Returns a [`Problem`] where that setup is running or cannot be proved stopped,
/// where this run has nowhere it knows to keep an archive, or for any reason
/// [`capture`] gives.
pub async fn existing(
    ctx: &Ctx,
    project: &str,
    host_paths: &[String],
) -> Result<Report, Box<Problem>> {
    let claim = engine::claimed(ctx, BACKUP).await?;
    let taken = taking_over(ctx, project, host_paths).await;
    engine::released(claim).await;
    taken
}

/// Capture the setup `project` with the stack held.
async fn taking_over(
    ctx: &Ctx,
    project: &str,
    host_paths: &[String],
) -> Result<Report, Box<Problem>> {
    quiesced::required_of(ctx, project, STILL_RUNNING, BACKUP).await?;

    let archives = ctx
        .archives
        .as_ref()
        .ok_or_else(|| Box::new(nowhere_to_keep()))?;

    capture(
        archives,
        &Hands::of(ctx),
        backup::plan(
            &Grounds::of(ctx, &archives.paths),
            &Scope::existing(project, host_paths),
            &[],
        ),
        Stamp::of(ctx, &data_root(ctx)),
        Taking::of(Retention::keeping(KEEP), ctx.dry_run),
        &Starting::of(ctx),
    )
    .await
}

/// The name that marks an archive's scope in its filename, so retention can tell a
/// whole-stack backup from a single service's without opening either.
fn scope_slug(scope: &Scope) -> String {
    match scope {
        Scope::WholeStack => "full".to_owned(),
        Scope::Service { name } => name.clone(),
        // Per project, so taking over two setups in turn does not leave the second
        // capture pruning the first — they protect different machines' worth of
        // configuration and neither is a spare copy of the other.
        Scope::Existing { project, .. } => format!("existing-{project}"),
    }
}

/// The filename a capture of `scope` taken at `stamp` is written under.
///
/// Carries the scope so retention keeps each kind of backup on its own count, and
/// the instant in whole seconds, which is legal in a name on every platform. Two
/// captures of the same scope within one second would name the same file; the
/// archive adapter refuses to overwrite one already there, so the collision
/// surfaces rather than silently replacing a backup.
fn archive_name(scope: &Scope, stamp: Instant) -> String {
    format!("{}-{}-{}.tar.gz", crate::PRODUCT, scope_slug(scope), stamp)
}

/// Prune the archives of this scope older than the retention count allows, oldest
/// first — but never the one just written.
///
/// Per scope, so a targeted single-service backup is never pruned merely because
/// later whole-stack ones are newer. Best-effort: the capture has already
/// succeeded, so a directory that cannot be listed leaves the pruning for next
/// time, and an archive that will not delete is left in place while the rest are
/// pruned. The archive just written is excluded whatever a skewed clock made its
/// recorded time, since keeping the freshest capture is the one thing retention
/// must not get wrong.
async fn prune(
    dir: &std::path::Path,
    retention: Retention,
    scope: &Scope,
    fresh: &str,
    archive: &dyn Archive,
) -> Vec<String> {
    let mut removed = Vec::new();
    for name in surplus(dir, retention, scope, fresh, archive).await {
        if archive.remove(dir, &name).await.is_ok() {
            removed.push(name);
        }
    }
    removed
}

/// Which archives of this scope retention has no more room for, oldest first.
///
/// The deciding half of [`prune`], apart from the removing half so a rehearsal can
/// report what a capture would drop without dropping it. One reckoning rather than
/// two: a preview worked out separately would be a second opinion about what retention
/// keeps, and the one nobody runs is the one that goes wrong — here, by naming an
/// archive as safe that the next real capture deletes.
async fn surplus(
    dir: &std::path::Path,
    retention: Retention,
    scope: &Scope,
    fresh: &str,
    archive: &dyn Archive,
) -> Vec<String> {
    let (Ok(existing), Ok(spared)) = (archive.existing(dir).await, spared::spared(dir)) else {
        return Vec::new();
    };
    let prefix = format!("{}-{}-", crate::PRODUCT, scope_slug(scope));
    let mine: Vec<_> = existing
        .into_iter()
        .filter(|backup| backup.name.starts_with(&prefix) && !spared.contains(&backup.name))
        .collect();
    retention
        .prune(mine)
        .into_iter()
        .map(|old| old.name)
        .filter(|name| name != fresh)
        .collect()
}

mod apart;
pub(crate) mod copied;
mod found;
mod refusing;
pub(crate) mod spared;
mod started;
mod unread;

pub use apart::{AccessLists, Named};
use copied::{is_unread, swept, Hands, Weighed};
use found::found;
pub use refusing::REFUSALS;
use refusing::{no_room, not_measured, not_written, nothing_to_keep, nowhere_to_keep, unproven};
use started::started;

#[cfg(test)]
mod tests;
