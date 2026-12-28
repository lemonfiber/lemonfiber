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

use crate::archive::{Archive, Archiving, Fault, Found, Space};
use crate::backup::{self, Grounds, Item, Manifest, Pace, Part, Plan, Ran, Retention, Scope};
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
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

/// Capture a configuration to a backup archive under `paths`, pruning older ones
/// beyond the retention count.
///
/// The room is measured before anything is written and the capture refused where
/// the estimate plus headroom would not fit, so an insufficient disk is caught
/// before the capture begins rather than part-way through it. The `manifest` the
/// [`crate::backup`] plan describes — stamped with the `product_version`, `stamp`
/// and `data_root` the surface supplies — is written into the archive, marked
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
pub async fn capture(
    archives: &Archiving,
    plan: Plan,
    product_version: &str,
    stamp: Instant,
    data_root: &str,
    taking: Taking,
    starting: &Starting,
) -> Result<Report, Box<Problem>> {
    let (paths, archive) = (&archives.paths, archives.vault.as_ref());
    let scope = plan.scope.clone();
    let dir = paths.backups();

    let (held, empty) = held(archive, &plan).await?;
    if held.is_empty() {
        return Err(Box::new(nothing_to_keep(&scope)));
    }
    let (plan, missing) = plan.holding(held, &empty);

    let space = roomy(archive, &dir, &plan).await?;

    let manifest = Manifest::describe(&plan, product_version, stamp, data_root);
    let name = archive_name(&scope, stamp);
    let dest = dir.join(&name);
    if taking.rehearsing {
        return Ok(Report {
            path: dest,
            scope: manifest.scope,
            sensitive: manifest.sensitive,
            missing,
            pruned: surplus(&dir, taking.retention, &scope, &name, archive).await,
            pace: Pace::of(space.needed),
            rehearsed: true,
        });
    }
    packed(archive, (&dest, &manifest), &plan, space, starting).await?;

    let pruned = prune(&dir, taking.retention, &scope, &name, archive).await;

    Ok(Report {
        path: dest,
        scope: manifest.scope,
        sensitive: manifest.sensitive,
        missing,
        pruned,
        pace: Pace::of(space.needed),
        rehearsed: false,
    })
}

/// The room `plan` would take in an archive written beneath `dir`, against what is free.
///
/// # Errors
///
/// Where it could not be measured, or would not fit.
async fn roomy(archive: &dyn Archive, dir: &Path, plan: &Plan) -> Result<Space, Box<Problem>> {
    let space = archive
        .space(dir, &plan.items)
        .await
        .map_err(|fault| Box::new(not_measured(&fault)))?;
    if space.fits(HEADROOM) {
        Ok(space)
    } else {
        Err(Box::new(no_room(space)))
    }
}

/// Write what `plan` copies into the archive at `dest`, described by `manifest`, its
/// reading kept as it goes.
///
/// # Errors
///
/// Where it could not be written.
async fn packed(
    archive: &dyn Archive,
    (dest, manifest): (&Path, &Manifest),
    plan: &Plan,
    space: Space,
    starting: &Starting,
) -> Result<(), Box<Problem>> {
    let meter = starting.begin(What::Backup, plan.scope.clone(), space.needed, plan.areas());
    let written = archive
        .write(
            dest,
            manifest,
            &plan.items,
            Arc::clone(&meter) as Arc<dyn Meter>,
        )
        .await;
    drop(meter);
    written.map_err(|fault| Box::new(not_written(&fault)))
}

/// Write what `plan` copies into an archive at `dest`, taken at `stamp`: the room for it
/// measured first, and nothing pruned, since whoever asked decides how long it is kept.
/// Answers where in the archive each item that held a file lies, with none written where no
/// item did.
///
/// # Errors
///
/// Where this run has nowhere it knows to keep an archive, an item that is there could not
/// be read, the room could not be measured or is not there, or the archive could not be
/// written.
pub(crate) async fn set_aside(
    ctx: &Ctx,
    plan: Plan,
    dest: &Path,
    stamp: Instant,
) -> Result<Vec<String>, Box<Problem>> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or_else(|| Box::new(nowhere_to_keep()))?;
    let archive = archives.vault.as_ref();
    let held = filled(archive, &plan.items).await?;
    let (plan, _) = plan.holding(held, &[]);
    if plan.items.is_empty() {
        return Ok(Vec::new());
    }
    let space = roomy(archive, crate::within::directory_of(dest), &plan).await?;
    let manifest = Manifest::describe(&plan, env!("CARGO_PKG_VERSION"), stamp, data_root(ctx));
    packed(archive, (dest, &manifest), &plan, space, &Starting::of(ctx)).await?;
    Ok(plan.areas().into_iter().map(|(area, _)| area).collect())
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
        .ok_or_else(|| Box::new(quiesced::unproven(STILL_RUNNING, BACKUP)))?;
    let plan =
        backup::plan(&grounds, &scope, &declared).proven_by(&grounds, &known, &declared, &started);
    capture(
        archives,
        plan,
        env!("CARGO_PKG_VERSION"),
        ctx.stamp(),
        &data_root,
        Taking::of(Retention::keeping(KEEP), ctx.dry_run),
        &Starting::of(ctx),
    )
    .await
}

/// Each item of `plan` that holds a file to copy, and each service of it that is there and
/// holds none.
///
/// # Errors
///
/// Returns the refusal where one could not be read, or where a part that has run is not
/// there.
async fn held(archive: &dyn Archive, plan: &Plan) -> Result<(Vec<Item>, Vec<Item>), Box<Problem>> {
    let refused = |fault: Fault| Box::new(unread::shut(&fault));
    let looked_for: Vec<Item> = plan.parts.iter().map(|part| part.item.clone()).collect();
    let judged = archive.found(&looked_for).await.map_err(refused)?;
    let parts = || plan.parts.iter().zip(&judged);
    let gone: Vec<(&Part, &Ran)> = parts()
        .filter(|(_, found)| **found == Found::Absent)
        .filter_map(|(part, _)| part.ran.as_ref().map(|ran| (part, ran)))
        .collect();
    if let Some((first, ran)) = gone.first() {
        return Err(Box::new(unread::gone(first, ran, &gone)));
    }
    let empty = parts()
        .filter(|(part, found)| **found == Found::Empty && part.service.is_some())
        .map(|(part, _)| part.item.clone())
        .collect();
    Ok((filled(archive, &plan.items).await?, empty))
}

/// Each of `items` that holds a file to copy.
///
/// # Errors
///
/// Returns the refusal where one could not be read.
async fn filled(archive: &dyn Archive, items: &[Item]) -> Result<Vec<Item>, Box<Problem>> {
    let found = archive.found(items).await;
    let found = found.map_err(|fault| Box::new(unread::shut(&fault)))?;
    let held = items.iter().zip(found);
    Ok(held
        .filter(|(_, found)| *found == Found::Held)
        .map(|(item, _)| item.clone())
        .collect())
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
        backup::plan(
            &Grounds::of(ctx, &archives.paths),
            &Scope::existing(project, host_paths),
            &[],
        ),
        env!("CARGO_PKG_VERSION"),
        ctx.stamp(),
        &data_root(ctx),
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

mod refusing;
pub(crate) mod spared;
mod started;
mod unread;

pub use refusing::REFUSALS;
use refusing::{no_room, not_measured, not_written, nothing_to_keep, nowhere_to_keep};
use started::started;

#[cfg(test)]
mod tests;
