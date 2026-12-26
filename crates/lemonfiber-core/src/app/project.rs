//! The project this machine runs: generated from the stack's manifest, the plugins
//! installed here and the fillers chosen, and kept beneath the project directory as a
//! materialised file. Every Compose invocation reads it, with the operator's overlay
//! merged over it and nothing else.

mod converging;
mod copying;
mod fencing;
mod host;
mod linking;
mod mounting;
mod moving;
mod networking;
pub(crate) mod passing;
mod preparing;
mod profiled;
mod rendering;
mod retiring;
mod secrets;
mod sourcing;
mod sweeping;

use std::collections::BTreeSet;
use std::path::PathBuf;

use lemonfiber_manifest::Manifest;

use super::Ctx;
use crate::error::codes::stack::PROJECT_EDITED;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::materialised::{checksum, decide, diff, Decision, Materialised};
use crate::model::StackEdit;
use crate::plugin::Installed;
use crate::project::{Project, FILE};
use crate::settings::Resolved;
use crate::stack::Failure;
use crate::topology::Topology;
use crate::wiring::Chosen;

pub(crate) use converging::renewed;
pub(crate) use copying::{pending as copies, Copies};
pub(crate) use fencing::asked_inside;
#[cfg(test)]
pub(crate) use fencing::{ASKED as FENCE_ASKED, PROBED as FENCE_PROBED};
pub(crate) use host::{asked as host_asked, Asked};
pub(crate) use linking::unlinked;
pub(crate) use moving::{beneath as moved_beneath, moved};
pub(crate) use networking::{
    ensured as networks_ensured, taken_down as networks_taken_down, Networking,
};
pub(crate) use passing::readied as pass_readied;
pub(crate) use preparing::prepared;
pub(crate) use rendering::unrendered;
pub(crate) use retiring::{retired, still_there};
pub(crate) use secrets::written as secrets_written;
pub(crate) use sweeping::{swept, unwritten_taken_down, Sweep};

/// The operation what the project's own upkeep changes is journalled under.
pub(crate) const OPERATION: &str = "project";

/// The files beneath the project directory lemonfiber writes, each by its name: the
/// project itself and the profiles a start reads beside it.
pub(crate) const WRITTEN: [&str; 2] = [FILE, profiled::FILE];

/// The directory the project is kept in and Compose resolves it against.
pub(crate) fn directory(ctx: &Ctx) -> Option<PathBuf> {
    super::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref())
}

/// Whether `change` is the project's rather than whatever operation journalled it: the
/// project written, or a directory made on the way to where it is kept.
pub(crate) fn holds(ctx: &Ctx, change: &Change) -> bool {
    crate::project::is_written(change)
        || match (&change.kind, directory(ctx)) {
            (Kind::Made { path }, Some(directory)) => directory.starts_with(path),
            _ => false,
        }
}

/// Every service the project on disk runs, with the operator's overlay merged after it,
/// that would see the data location through more than one mount.
pub(crate) fn crowded(ctx: &Ctx) -> Vec<crate::project::overlay::Crowded> {
    let settings = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|file| crate::config::store::read(file).ok())
        .unwrap_or_default();
    let overlays: Vec<String> = ctx
        .settings
        .overlays
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect();
    crate::project::overlay::crowded(
        &held(ctx).unwrap_or_default(),
        &overlays,
        crate::project::entry::LIBRARY_TARGET,
        &|name| settings.get(name).map(str::to_owned),
    )
}

/// Where the project is kept.
pub(crate) fn path(ctx: &Ctx) -> Option<PathBuf> {
    directory(ctx).map(|directory| directory.join(FILE))
}

/// The project `manifest` and `installed` come to under `chosen`, with every value read
/// as `resolved` answers it.
pub(crate) fn generated(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    resolved: &Resolved,
) -> Project {
    resolved.project(|reading| crate::project::generated(manifest, installed, chosen, reading))
}

/// The project as this machine stands: its manifest, the plugins installed here and the
/// fillers chosen here.
pub(crate) fn current(ctx: &Ctx, manifest: &Manifest, installed: &[Installed]) -> Project {
    generated(
        manifest,
        installed,
        &super::targets::chosen_fillers(ctx),
        &Resolved::of(ctx, Some(manifest), installed),
    )
}

/// What this machine's project, written from `manifest` and `installed`, holds behind a
/// fence or beside an egress.
pub(crate) fn guarded(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
) -> crate::project::Guarded {
    let resolved = Resolved::of(ctx, Some(manifest), installed);
    crate::project::guarded(
        manifest,
        installed,
        &super::targets::chosen_fillers(ctx),
        pinned(ctx).is_some(),
        &|name| resolved.setting(name),
    )
}

/// The networks this machine's project places every service on.
///
/// # Errors
///
/// Where the register of installed plugins cannot be read.
pub(crate) fn topology(ctx: &Ctx, manifest: &Manifest) -> Result<Topology, Box<Problem>> {
    let register = super::plugins::read(ctx)?;
    Ok(placed_on(ctx, manifest, register.installed()))
}

/// The networks `manifest`'s services and `installed`'s are placed on here, as the
/// operator's settings stand.
pub(crate) fn placed_on(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[crate::plugin::Installed],
) -> Topology {
    let resolved = Resolved::of(ctx, Some(manifest), installed);
    crate::project::topology(
        manifest,
        installed,
        &super::targets::chosen_fillers(ctx),
        pinned(ctx).is_some(),
        &|name| resolved.setting(name),
    )
}

/// The image the pass service runs, where one is pinned for this release by a build made
/// from this build's commit.
pub(crate) fn pinned(ctx: &Ctx) -> Option<String> {
    let commit = ctx.built_from?;
    held_as(ctx, crate::pass::PINNED)
        .and_then(|held| crate::pass::pinned(&held, crate::stack::RUNNING, commit))
}

/// The group owning the render devices of the engine's host, as the engine last answered
/// it, where it answered one.
pub(crate) fn render_group(ctx: &Ctx) -> Option<u32> {
    held_as(ctx, crate::fence::RENDER_HELD).and_then(|held| crate::fence::group(&held))
}

/// The addresses of the engine's host, as the engine last answered them for a fence or
/// an egress, where it answered.
pub(crate) fn host_addresses(ctx: &Ctx) -> Vec<std::net::IpAddr> {
    held_as(ctx, crate::fence::HELD)
        .map(|held| crate::fence::kept(&held))
        .unwrap_or_default()
}

/// Each network of the project, by declared name, as the engine last answered it.
pub(crate) fn networks_answered(
    ctx: &Ctx,
) -> std::collections::BTreeMap<String, crate::fence::Answered> {
    held_as(ctx, crate::fence::NETWORKS_HELD)
        .map(|held| crate::fence::answered(&held))
        .unwrap_or_default()
}

/// Whether the engine's containers held the rules a fence installs, as the engine last
/// answered.
pub(crate) fn nftables_held(ctx: &Ctx) -> bool {
    held_as(ctx, crate::fence::NFTABLES_HELD).is_some_and(|held| crate::fence::holds(&held))
}

/// The profiles of the services `services` run inside, which Compose has to activate for
/// them to start.
pub(crate) fn hosting(
    manifest: &Manifest,
    installed: &[Installed],
    project: &Project,
    services: &[String],
) -> BTreeSet<String> {
    crate::project::hosting(manifest, installed, &project.topology, services)
}

/// What starting or removing `installed`'s services addresses beside them, with everything
/// else installed here.
#[derive(Debug, Default)]
pub(crate) struct Alongside {
    /// The profiles of the services they run inside, which have to be active as well as
    /// their own.
    pub(crate) profiles: BTreeSet<String>,
    /// The egress written beside each of them declaring egress, by its id.
    pub(crate) egresses: Vec<String>,
    /// The fence written beside each of them running behind one, by its id.
    pub(crate) fences: Vec<String>,
}

/// What starting or removing `installed`'s services addresses beside them, as the project
/// this machine writes with `installed` among what is installed here. Nothing where the
/// stack or the register cannot be read.
pub(crate) fn alongside(ctx: &Ctx, installed: &Installed) -> Alongside {
    let services: Vec<String> = installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .collect();
    ctx.stack
        .checked_manifest(ctx.today())
        .ok()
        .zip(super::plugins::read(ctx).ok())
        .map(|(manifest, register)| {
            let beside = super::plugins::beside(&register, installed);
            let project = current(ctx, &manifest, &beside);
            Alongside {
                profiles: hosting(&manifest, &beside, &project, &services),
                egresses: project.egresses_of(&services),
                fences: project.fences_of(&services),
            }
        })
        .unwrap_or_default()
}

/// The id of the fence `service` runs behind where it runs behind one: nothing where a
/// service of the stack or of a plugin installed here holds that id itself, or where the
/// stack or the register cannot be read to say so.
pub(crate) fn fence_beside(ctx: &Ctx, service: &str) -> Option<String> {
    let fence = crate::fence::of(service);
    let manifest = ctx.stack.manifest().ok()?;
    let register = super::plugins::read(ctx).ok()?;
    let held = manifest.services.iter().any(|one| one.id == fence)
        || register
            .installed()
            .iter()
            .flat_map(|one| &one.services)
            .any(|placed| placed.service == fence);
    (!held).then_some(fence)
}

/// The profiles starting or stopping `service` on its own has to activate: its own, and
/// that of each service a service under one of them runs inside, beside everything
/// installed here. Nothing where the stack or the register cannot be read.
pub(crate) fn activating(ctx: &Ctx, service: &str) -> BTreeSet<String> {
    ctx.stack
        .checked_manifest(ctx.today())
        .ok()
        .zip(super::plugins::read(ctx).ok())
        .map(|(manifest, register)| {
            let installed = register.installed();
            let topology = placed_on(ctx, &manifest, installed);
            let own = crate::project::profile_of(&manifest, installed, service)
                .into_iter()
                .collect();
            crate::project::closed(&manifest, installed, &topology, own)
        })
        .unwrap_or_default()
}

/// What the project holds on disk, where it is there.
pub(crate) fn held(ctx: &Ctx) -> Option<String> {
    held_as(ctx, FILE)
}

/// What the file `name` beneath the project directory holds, where it is there.
fn held_as(ctx: &Ctx, name: &str) -> Option<String> {
    let directory = directory(ctx)?;
    crate::within::read_unlinked(
        ctx.seams.confined.as_ref(),
        &directory.join(name),
        &directory,
    )
    .ok()
    .flatten()
}

/// The record of what lemonfiber last wrote, beside the settings.
fn record_path(ctx: &Ctx) -> Option<PathBuf> {
    ctx.settings
        .env_file
        .as_deref()
        .map(super::bounded::record_beside)
}

/// Refuse where `DATA_ROOT` names a data root no project may be written from.
///
/// # Errors
///
/// Naming the value and why, where it is refused.
pub(crate) fn rooted(ctx: &Ctx) -> Result<(), Box<Problem>> {
    refused_root(ctx).map_or(Ok(()), |refused| Err(Box::new(refused)))
}

/// Why the data root `DATA_ROOT` names is refused, where it is.
pub(crate) fn refused_root(ctx: &Ctx) -> Option<Problem> {
    ctx.settings
        .env_file
        .as_deref()
        .and_then(|file| crate::config::store::read(file).ok())
        .and_then(|file| crate::config::data_root_refused(&file))
}

/// Refuse where the project on disk is not what lemonfiber last wrote there. A machine
/// with nowhere to keep the record has nothing to tell an edit by, and is refused by
/// whatever would write.
///
/// # Errors
///
/// Naming the project, where somebody edited it.
pub(crate) fn unedited(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let (Some(text), Some(at)) = (held(ctx), record_path(ctx)) else {
        return Ok(());
    };
    let record: Materialised = super::record::kept(Some(&at));
    if record.checksum(FILE) == Some(checksum(text.as_bytes())) {
        return Ok(());
    }
    let at = path(ctx).unwrap_or_default();
    Err(Box::new(edited(&at.display().to_string())))
}

/// The project at `at` was edited, so a change that writes it was refused.
fn edited(at: &str) -> Problem {
    Problem::new(
        PROJECT_EDITED,
        format!("{at} was edited, so nothing was changed"),
        "The project is lemonfiber's output, written again by every change to what runs, and \
         writing it now would discard the edit.",
        Remedy::new("Move the edit into overlay.yml in lemonfiber's configuration directory")
            .with_detail("then lemonfiber reset puts the project back"),
    )
    .in_state(State::Guided)
}

/// Journal the overlay where it changed since the journal last recorded it, by content:
/// what writing the project owes it.
///
/// # Errors
///
/// Returns the [`Problem`] for a journal that cannot be read or written.
pub(crate) fn overlaid(ctx: &Ctx) -> Result<(), Box<Problem>> {
    crate::overlay::journalled(ctx).map_err(|failure| Box::new(failure.problem()))
}

/// Write `text` as the project and record it as lemonfiber's own, with the profiles
/// beside it.
///
/// # Errors
///
/// Where there is no project directory, or the project cannot be written.
pub(crate) fn kept(ctx: &Ctx, text: &str) -> Result<(), Failure> {
    kept_as(ctx, FILE, text)?;
    profiled::kept(ctx, text)
}

/// Write `text` as the file `name` beneath the project directory and record it as
/// lemonfiber's own.
fn kept_as(ctx: &Ctx, name: &str, text: &str) -> Result<(), Failure> {
    let directory = directory(ctx).ok_or(Failure::NowhereToWrite)?;
    let target = directory.join(name);
    std::fs::create_dir_all(&directory)
        .and_then(|()| {
            crate::within::write_unlinked(
                ctx.seams.confined.as_ref(),
                &target,
                &directory,
                text.as_bytes(),
            )
        })
        .map_err(|why| Failure::NotWritten {
            path: target,
            reason: why.to_string(),
        })?;
    recorded(ctx, name, text);
    Ok(())
}

/// Record `text` as what lemonfiber last wrote as the file `name`.
fn recorded(ctx: &Ctx, name: &str, text: &str) {
    let at = record_path(ctx);
    let mut record: Materialised = super::record::kept(at.as_deref());
    record.record(name, checksum(text.as_bytes()));
    let _ = super::record::keep(at.as_deref(), &record);
}

/// Which pass a lifecycle command makes over the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    /// Write it where it is lemonfiber's, keeping an operator's edit.
    Write,
    /// Write it over an operator's edit too.
    Reset,
    /// Write nothing, and say what an edit holds.
    Preview,
}

/// Write `text` as the project as `pass` says, answering with an operator's edit and
/// what it differs by, where there is one.
///
/// # Errors
///
/// Where there is no project directory, or the project cannot be read or written.
pub(crate) fn materialised(
    ctx: &Ctx,
    text: &str,
    pass: Pass,
) -> Result<Option<StackEdit>, Failure> {
    materialised_with(ctx, text, pass, None)
}

/// The same, with the profiles of a start written beside it where `started` names them,
/// and those of the last start kept otherwise.
///
/// # Errors
///
/// Where there is no project directory, or the project cannot be read or written.
pub(crate) fn materialised_with(
    ctx: &Ctx,
    text: &str,
    pass: Pass,
    started: Option<&BTreeSet<String>>,
) -> Result<Option<StackEdit>, Failure> {
    let edit = materialised_as(ctx, FILE, text, pass)?;
    if pass != Pass::Preview {
        started.map_or_else(
            || profiled::kept(ctx, text),
            |profiles| profiled::started(ctx, profiles, text),
        )?;
    }
    Ok(edit)
}

/// Write `text` as the file `name` beneath the project directory as `pass` says,
/// answering with an operator's edit and what it differs by, where there is one.
fn materialised_as(
    ctx: &Ctx,
    name: &str,
    text: &str,
    pass: Pass,
) -> Result<Option<StackEdit>, Failure> {
    if crate::unmanaged::covers(&ctx.settings.unmanaged, name) {
        return Ok(None);
    }
    let directory = directory(ctx).ok_or(Failure::NowhereToWrite)?;
    let target = directory.join(name);
    let on_disk = crate::within::read_unlinked(ctx.seams.confined.as_ref(), &target, &directory)
        .map_err(|reason| Failure::NotWritten {
            path: target.clone(),
            reason,
        })?;
    let record: Materialised = super::record::kept(record_path(ctx).as_deref());
    let decision = decide(
        record.checksum(name),
        on_disk.as_deref().map(|disk| checksum(disk.as_bytes())),
        checksum(text.as_bytes()),
    );
    let edit = (decision == Decision::Preserve).then(|| StackEdit {
        path: name.to_owned(),
        diff: diff(on_disk.as_deref().unwrap_or_default(), text),
    });
    match (decision, pass) {
        (Decision::Write, Pass::Write | Pass::Reset) | (Decision::Preserve, Pass::Reset) => {
            kept_as(ctx, name, text)?;
        }
        (Decision::Fresh, Pass::Write | Pass::Reset) => recorded(ctx, name, text),
        _ => {}
    }
    Ok(edit)
}

/// Write the project `manifest` and `installed` come to, where it changes, journalled
/// under `operation` at `stamp`: what a change to what is installed leaves behind.
///
/// # Errors
///
/// Where the project was edited, or the record of the change or the project cannot be
/// written.
pub(crate) fn rewritten(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    operation: &str,
    stamp: Instant,
) -> Result<(), Box<Problem>> {
    let text = current(ctx, manifest, installed).text;
    let previous = held(ctx);
    if previous.as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    rooted(ctx)?;
    unedited(ctx)?;
    let paths = super::targets::layout(ctx)
        .ok_or_else(|| Box::new(crate::config::store::Failure::Nowhere.problem()))?;
    let at = path(ctx).unwrap_or_default();
    crate::app::recover::journalled(
        &paths.journal(),
        &[change(&at, previous, &text, operation, stamp)],
    )
    .map_err(|failure| Box::new(failure.problem()))?;
    kept(ctx, &text).map_err(|failure| Box::new(failure.problem()))?;
    overlaid(ctx)?;
    secrets_written(ctx, manifest, installed).map_err(|failure| Box::new(failure.problem()))
}

/// The journal entry for writing the project at `at`: written over where it held
/// `previous`, made where it held nothing.
pub(crate) fn change(
    at: &std::path::Path,
    previous: Option<String>,
    text: &str,
    operation: &str,
    stamp: Instant,
) -> Change {
    let path = at.display().to_string();
    Change {
        at: stamp,
        operation: operation.to_owned(),
        target: path.clone(),
        kind: match previous {
            Some(previous) => Kind::Rewritten {
                path,
                previous,
                written: checksum(text.as_bytes()),
            },
            None => Kind::Made { path },
        },
    }
}

#[cfg(test)]
mod tests;
