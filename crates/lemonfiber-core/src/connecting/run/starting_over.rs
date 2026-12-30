//! The request service starting over, where it knows the people of another media server.
//!
//! Once the operator agreed to it apart from the offer, a backup of it is made and unpacked to
//! find it readable, before anything else is changed. It is emptied only once the server let
//! lemonfiber in, so leaving before that keeps every request. Its whole directory is moved
//! aside in one step and the files it first starts with are laid in its place; one cut off
//! between the two is found by what was moved aside, and finished by the next run.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::app::plugins::writing::{first_files, laid};
use crate::app::targets::connected::{recorded, Connected, StartingOver};
use crate::app::{engine, project, record, targets, Ctx};
use crate::backup::area;
use crate::config::paths::CONNECTED;
use crate::connecting::refusing;
use crate::copying::Meter;
use crate::error::{Diagnose, Problem};
use crate::plugin::{configuration, Installed};

/// What a claim on the stack says it is held for.
const DOING: &str = "starting the request service over";

/// What the name of a directory moved aside ends in.
const ASIDE: &str = ".before-starting-over";

/// The directory a backup is unpacked into to be found readable.
const PROOF: &str = ".proof";

/// The request service here, where it knows the people of another media server.
///
/// # Errors
///
/// Where it does not say, or is none that can start over.
pub(super) async fn used(ctx: &Ctx) -> Result<Option<StartingOver>, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(why.problem()))?;
    let fillers = targets::fillers_here(ctx, &manifest);
    let Some(filler) = targets::request_service(&fillers) else {
        return Ok(None);
    };
    let answered = match targets::requests_as_owner(ctx, filler).await {
        Some(requests) => requests.initialized().await.ok(),
        None => None,
    };
    match answered {
        Some(false) => Ok(None),
        Some(true) => {
            let part = fillers.fronted_by(filler).unwrap_or(filler);
            part.brought_by()
                .map(|plugin| {
                    Some(StartingOver {
                        service: part.id.clone(),
                        name: part.name.clone(),
                        plugin: plugin.to_owned(),
                        emptied: false,
                    })
                })
                .ok_or_else(|| Box::new(refusing::requests_in_use(&part.name)))
        }
        None => Err(Box::new(refusing::requests_unread(&filler.name))),
    }
}

/// Hold what the operator agreed to against what starts over.
///
/// # Errors
///
/// Where `over` starts over and they did not agree to it, or nothing does and they did.
pub(super) fn agreed(over: Option<&StartingOver>, agree: bool) -> Result<(), Box<Problem>> {
    match (over, agree) {
        (Some(over), false) => Err(Box::new(refusing::start_over_unagreed(&over.name))),
        (None, true) => Err(Box::new(refusing::nothing_starts_over())),
        (Some(_), true) | (None, false) => Ok(()),
    }
}

/// Make a backup of `over` and find it readable, the service stopped for the while.
///
/// # Errors
///
/// Why it could not be, which leaves the service running as it was.
pub(super) async fn backed_up(ctx: &Ctx, over: &StartingOver) -> Result<(), Box<Problem>> {
    let refused = |why: String| Box::new(refusing::not_started_over(&over.name, &why));
    first_files(ctx, &installed(ctx, over)?, &over.service).map_err(refused)?;
    let stack = stack(ctx)?;
    let claim = engine::claimed(ctx, DOING).await?;
    let taken = match engine::ran(ctx, &stack, &over.service, false).await {
        Ok(()) => captured(ctx, &claim, over).await,
        Err(why) => Err(refused(why)),
    };
    let started = engine::ran(ctx, &stack, &over.service, true).await;
    engine::released(claim).await;
    taken?;
    started.map_err(refused)
}

/// Capture `over` and unpack what was captured into a directory of its own, which goes again.
async fn captured(
    ctx: &Ctx,
    claim: &engine::Claim,
    over: &StartingOver,
) -> Result<(), Box<Problem>> {
    let refused = |why: String| Box::new(refusing::not_started_over(&over.name, &why));
    let report = crate::backup::run::behind(ctx, claim, Some(over.service.clone())).await?;
    if let Some(missing) = report.missing.first() {
        return Err(refused(format!("its backup does not hold {missing}")));
    }
    let Some(archives) = &ctx.archives else {
        return Ok(());
    };
    let into = archives.paths.backups().join(PROOF);
    let _ = crate::within::removed(&into);
    let targets = [(format!("{}/{}", area::SERVICES, over.service), into.clone())];
    let read = archives
        .vault
        .extract(&report.path, &targets, Arc::new(Untold) as Arc<dyn Meter>)
        .await;
    let _ = crate::within::removed(&into);
    read.map_err(|fault| refused(format!("its backup cannot be read: {}", fault.message)))
}

/// A copy nobody is told of.
struct Untold;

impl Meter for Untold {
    fn whole(&self, _bytes: u64) {}
    fn writing(&self, _entry: &str) {}
    fn wrote(&self, _bytes: u64) {}
}

/// Start the request service over where the operator agreed to it and lemonfiber was let in,
/// or finish doing so.
///
/// # Errors
///
/// Why it could not, which leaves it for the next run.
pub(crate) async fn resumed(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let over = recorded(ctx)?
        .filter(|connected| connected.account.is_some() && !ctx.dry_run)
        .and_then(|connected| connected.starting_over);
    let Some(over) = over else {
        return Ok(());
    };
    let claim = engine::claimed(ctx, DOING).await?;
    let started = started_over(ctx, over).await;
    engine::released(claim).await;
    started
}

/// Empty `over` where it was not yet, start it, and take away what was moved aside.
async fn started_over(ctx: &Ctx, over: StartingOver) -> Result<(), Box<Problem>> {
    let refused = |why: String| Box::new(refusing::not_started_over(&over.name, &why));
    let stack = stack(ctx)?;
    if !over.emptied {
        let installed = installed(ctx, &over)?;
        engine::ran(ctx, &stack, &over.service, false)
            .await
            .map_err(refused)?;
        if let Err(why) = emptied(ctx, &installed, &stack, &over.service) {
            put_back(ctx, &stack, &over.service);
            let _ = engine::ran(ctx, &stack, &over.service, true).await;
            return Err(refused(why));
        }
        noted(
            ctx,
            Some(StartingOver {
                emptied: true,
                ..over.clone()
            }),
        )?;
    }
    engine::ran(ctx, &stack, &over.service, true)
        .await
        .map_err(refused)?;
    let aside = aside(&stack, &over.service);
    if !stands(&aside) || crate::within::removed(&aside).is_ok() {
        noted(ctx, None)?;
    }
    Ok(())
}

/// Move the directory of `service` aside, where it was not yet, and lay the files it first
/// starts with in its place.
fn emptied(ctx: &Ctx, installed: &Installed, stack: &Path, service: &str) -> Result<(), String> {
    let files = first_files(ctx, installed, service)?;
    let (at, aside) = (configuration(stack, service), aside(stack, service));
    if !stands(&aside) {
        ctx.seams
            .confined
            .moved(&at, &aside, stack)
            .map_err(|fault| fault.message)?;
    } else if stands(&at) {
        crate::within::removed(&at).map_err(|why| why.to_string())?;
    }
    laid(ctx, installed, stack, files)
}

/// Put the directory of `service` back as it was, where it was moved aside.
fn put_back(ctx: &Ctx, stack: &Path, service: &str) {
    let (at, aside) = (configuration(stack, service), aside(stack, service));
    if stands(&aside) {
        let _ = crate::within::removed(&at);
        let _ = ctx.seams.confined.moved(&aside, &at, stack);
    }
}

/// Leave the request service whole where the connection ends before it started over: put back
/// where it was moved aside and stands as nothing yet, and what was moved aside taken away
/// where it did start over.
///
/// # Errors
///
/// Why the services it stops for that could not be claimed.
pub(super) async fn left(ctx: &Ctx, connected: &Connected) -> Result<(), Box<Problem>> {
    let Some(over) = &connected.starting_over else {
        return Ok(());
    };
    let stack = stack(ctx)?;
    let aside = aside(&stack, &over.service);
    if !stands(&aside) {
        return Ok(());
    }
    if over.emptied {
        let _ = crate::within::removed(&aside);
        return Ok(());
    }
    let claim = engine::claimed(ctx, DOING).await?;
    let _ = engine::ran(ctx, &stack, &over.service, false).await;
    put_back(ctx, &stack, &over.service);
    let _ = engine::ran(ctx, &stack, &over.service, true).await;
    engine::released(claim).await;
    Ok(())
}

/// Where the directory of `service` beneath `stack` is moved to.
fn aside(stack: &Path, service: &str) -> PathBuf {
    configuration(stack, &format!("{service}{ASIDE}"))
}

/// Whether anything is at `path`, a link itself included.
fn stands(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Write down how far the request service is with starting over.
fn noted(ctx: &Ctx, over: Option<StartingOver>) -> Result<(), Box<Problem>> {
    record::changed::<Option<Connected>>(ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            connected.starting_over.clone_from(&over);
        }
    })
}

/// The directory the stack stands in.
fn stack(ctx: &Ctx) -> Result<PathBuf, Box<Problem>> {
    project::directory(ctx)
        .ok_or_else(|| Box::new(crate::config::store::Failure::Nowhere.problem()))
}

/// The plugin that brings `over`, as it is installed.
fn installed(ctx: &Ctx, over: &StartingOver) -> Result<Installed, Box<Problem>> {
    crate::app::plugins::read(ctx)?
        .installed()
        .iter()
        .find(|one| one.plugin == over.plugin)
        .cloned()
        .ok_or_else(|| {
            Box::new(refusing::not_started_over(
                &over.name,
                "the plugin that brings it is not installed",
            ))
        })
}

#[cfg(test)]
mod tests;
