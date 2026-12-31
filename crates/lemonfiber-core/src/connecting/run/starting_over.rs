//! The request service starting over, where it knows the people of another media server.
//!
//! Once the operator agreed to it apart from the offer, a backup of it is made and unpacked to
//! find it readable, before anything else is changed. It is emptied only once the server let
//! lemonfiber in, so leaving before that keeps every request, or, where the server is left,
//! once the one lemonfiber runs answers in its place. Another backup is made just before, with
//! the service stopped, so what was asked since the first is in one too. What its directory
//! holds is moved aside and the files it first starts with are laid in its place; one cut off
//! anywhere is found by what was moved aside, and finished by the next run.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::app::plugins::writing::{first_files, laid};
use crate::app::targets::connected::{recorded, Connected, StartingOver};
use crate::app::{engine, project, targets, Ctx};
use crate::backup::area;
use crate::connecting::refusing;
use crate::copying::Meter;
use crate::error::{Diagnose, Problem};
use crate::plugin::{configuration, Installed};

mod aside;

use aside::Aside;

/// What a claim on the stack says it is held for.
pub(super) const DOING: &str = "starting the request service over";

/// Said where what was moved aside could not be taken away.
const BESIDE: &str = "what it held before is still beside it and could not be taken away";

/// The directory a backup is unpacked into to be found readable.
const PROOF: &str = ".proof";

/// The request service here, where it knows the people of another media server than the one
/// that comes in its place. One that is emptied and not set up yet knows nobody.
///
/// # Errors
///
/// Where it does not say, and as `stuck` words it, where it is none that can start over.
pub(super) async fn used(
    ctx: &Ctx,
    stuck: fn(&str) -> Problem,
) -> Result<Option<StartingOver>, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(why.problem()))?;
    let fillers = targets::fillers_here(ctx, &manifest);
    let Some(filler) = targets::request_service(&fillers) else {
        return Ok(None);
    };
    if super::unset::unset(ctx)?.is_some() {
        return Ok(None);
    }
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
                        kept: None,
                        going_back: false,
                    })
                })
                .ok_or_else(|| Box::new(stuck(&part.name)))
        }
        None => Err(Box::new(refusing::requests_unread(&filler.name))),
    }
}

/// The request service that starts over as `connected` is left: one that knows the people
/// there, which it does not while its start over for that server never began.
///
/// # Errors
///
/// As [`used`].
pub(super) async fn used_there(
    ctx: &Ctx,
    connected: &Connected,
) -> Result<Option<StartingOver>, Box<Problem>> {
    let pending = connected.starting_over.as_ref();
    if pending.is_some_and(|over| !over.emptied && !over.going_back) {
        return Ok(None);
    }
    let over = used(ctx, refusing::requests_would_stay).await?;
    Ok(over.map(|over| StartingOver {
        going_back: true,
        ..over
    }))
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
    first_files(ctx, &brought(ctx, over)?, &over.service).map_err(refused)?;
    let stack = stack(ctx)?;
    let claim = engine::claimed(ctx, DOING).await?;
    let taken = match engine::ran(ctx, &stack, &over.service, false).await {
        Ok(()) => captured(ctx, &claim, over).await.map(drop),
        Err(why) => Err(refused(why)),
    };
    let started = engine::ran(ctx, &stack, &over.service, true).await;
    engine::released(claim).await;
    taken?;
    started.map_err(refused)
}

/// Capture `over` and unpack what was captured into a directory of its own, which goes again;
/// where what was captured is.
async fn captured(
    ctx: &Ctx,
    claim: &engine::Claim,
    over: &StartingOver,
) -> Result<PathBuf, Box<Problem>> {
    let refused = |why: String| Box::new(refusing::not_started_over(&over.name, &why));
    let report = crate::backup::run::behind(ctx, claim, Some(over.service.clone())).await?;
    if let Some(missing) = report.missing.first() {
        return Err(refused(format!("its backup does not hold {missing}")));
    }
    let Some(archives) = &ctx.archives else {
        return Ok(report.path);
    };
    let into = archives.paths.backups().join(PROOF);
    let _ = crate::within::removed(&into);
    let targets = [(format!("{}/{}", area::SERVICES, over.service), into.clone())];
    let read = archives
        .vault
        .extract(&report.path, &targets, Arc::new(Untold) as Arc<dyn Meter>)
        .await;
    let _ = crate::within::removed(&into);
    read.map(|()| report.path)
        .map_err(|fault| refused(format!("its backup cannot be read: {}", fault.message)))
}

/// Take away a backup that was unpacked to be found readable by a run that was cut off.
fn unproved(ctx: &Ctx) {
    if let Some(archives) = ctx.archives.as_ref().filter(|_| !ctx.dry_run) {
        let _ = crate::within::removed(&archives.paths.backups().join(PROOF));
    }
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
    unproved(ctx);
    let over = recorded(ctx)?
        .filter(|connected| connected.account.is_some() && !ctx.dry_run)
        .and_then(|connected| connected.starting_over)
        .filter(|over| !over.going_back);
    over_from_here(ctx, over).await
}

/// Start the request service over where the operator agreed to that as they left the server,
/// once the one lemonfiber runs answers in its place, or finish doing so.
///
/// # Errors
///
/// As [`resumed`].
pub(super) async fn gone_back(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let over = recorded(ctx)?
        .and_then(|connected| connected.starting_over)
        .filter(|over| over.going_back);
    over_from_here(ctx, over).await
}

/// Start `over` over, the stack claimed for the while.
async fn over_from_here(ctx: &Ctx, over: Option<StartingOver>) -> Result<(), Box<Problem>> {
    let Some(over) = over else {
        return Ok(());
    };
    if installed(ctx, &over)?.is_none() {
        ctx.narrator.say(&went(&over.name)).await;
        return noted(ctx, None);
    }
    let claim = engine::claimed(ctx, DOING).await?;
    let emptied = emptied(ctx, &claim, over).await;
    engine::released(claim).await;
    emptied
}

/// What is said of a request service, called `name`, that is no longer installed and so owes
/// nothing.
fn went(name: &str) -> String {
    format!("{name} is not installed any more, so it does not start over")
}

/// Empty `over` where it was not yet, once a backup holds what it held until now and it is written
/// down that it owes being set up, and take away what was moved aside. It stays stopped until it
/// is set up.
async fn emptied(
    ctx: &Ctx,
    claim: &engine::Claim,
    mut over: StartingOver,
) -> Result<(), Box<Problem>> {
    let name = over.name.clone();
    let refused = |why: String| Box::new(refusing::not_started_over(&name, &why));
    let stack = stack(ctx)?;
    let aside = Aside::of(&stack, &over.service);
    if !over.emptied {
        let installed = brought(ctx, &over)?;
        engine::ran(ctx, &stack, &over.service, false)
            .await
            .map_err(refused)?;
        if !aside.holds() {
            match captured(ctx, claim, &over).await {
                Ok(at) => {
                    ctx.narrator.say(&kept_until_now(&over.name, &at)).await;
                    over.kept = Some(at.display().to_string());
                    noted(ctx, Some(&over))?;
                }
                Err(why) => {
                    let _ = engine::ran(ctx, &stack, &over.service, true).await;
                    return Err(why);
                }
            }
        }
        super::unset::owed(ctx, &over)?;
        let emptied = first_files(ctx, &installed, &over.service).and_then(|files| {
            aside.taken(ctx.seams.confined.as_ref())?;
            laid(ctx, &installed, &stack, files)
        });
        if let Err(why) = emptied {
            return Err(match put_back(ctx, &stack, &over, &aside).await {
                Ok(()) => refused(why),
                Err(unreturned) => {
                    let why = format!("{why}, and {unreturned}");
                    Box::new(refusing::not_put_back(&over.name, &why))
                }
            });
        }
        over.emptied = true;
        noted(ctx, Some(&over))?;
    }
    if aside.forgotten() {
        noted(ctx, None)
    } else {
        let kept = over.kept.as_deref();
        Err(Box::new(refusing::emptied_not_set_up(&name, BESIDE, kept)))
    }
}

/// What is said once everything the request service, called `name`, held is in the backup `at`.
fn kept_until_now(name: &str, at: &Path) -> String {
    format!(
        "{name} starts over now. Everything it held until now, what was asked since you agreed \
         to this too, is in the backup {}",
        at.display()
    )
}

/// Have the engine read the directory of `over` anew, so the service is not started on what
/// it held before.
pub(super) async fn read_anew(ctx: &Ctx, stack: &Path, over: &StartingOver) -> Result<(), String> {
    let installed = brought(ctx, over).map_err(|why| why.summary)?;
    let placed = installed
        .services
        .iter()
        .find(|placed| placed.service == over.service)
        .ok_or_else(|| "the plugin that brings it does not say its image".to_owned())?;
    let image = format!("{}@{}", placed.image, placed.digest);
    ctx.seams
        .engine_volumes
        .read_anew(&configuration(stack, &over.service), &image)
        .await
        .map_err(|failure| failure.to_string())
}

/// Put back what `over` held, and start it once the engine was made to read it. What was
/// moved aside goes only then.
async fn put_back(
    ctx: &Ctx,
    stack: &Path,
    over: &StartingOver,
    aside: &Aside,
) -> Result<(), String> {
    aside.put_back()?;
    read_anew(ctx, stack, over).await?;
    aside.settled()?;
    super::unset::whole(ctx).map_err(|why| why.summary)?;
    let _ = engine::ran(ctx, stack, &over.service, true).await;
    Ok(())
}

/// Leave the request service whole where the connection ends before it started over: put back
/// where it was moved aside and stands as nothing yet, and what was moved aside taken away
/// where it did start over.
///
/// # Errors
///
/// Why the services it stops for that could not be claimed, or what it held not put back,
/// which leaves it stopped.
pub(super) async fn left(ctx: &Ctx, connected: &Connected) -> Result<(), Box<Problem>> {
    let Some(over) = connected
        .starting_over
        .as_ref()
        .filter(|over| !over.going_back)
    else {
        return Ok(());
    };
    let stack = stack(ctx)?;
    let aside = Aside::of(&stack, &over.service);
    if over.emptied || !aside.holds() {
        if !over.emptied {
            super::unset::whole(ctx)?;
        }
        return if aside.forgotten() {
            Ok(())
        } else {
            let kept = over.kept.as_deref();
            Err(Box::new(if over.emptied {
                refusing::emptied_not_set_up(&over.name, BESIDE, kept)
            } else {
                refusing::not_started_over(&over.name, BESIDE)
            }))
        };
    }
    let claim = engine::claimed(ctx, DOING).await?;
    let _ = engine::ran(ctx, &stack, &over.service, false).await;
    let returned = put_back(ctx, &stack, over, &aside).await;
    engine::released(claim).await;
    returned.map_err(|why| Box::new(refusing::not_put_back(&over.name, &why)))
}

/// Write down how far the request service is with starting over.
fn noted(ctx: &Ctx, over: Option<&StartingOver>) -> Result<(), Box<Problem>> {
    super::changed(ctx, &mut |connected| {
        connected.starting_over = over.cloned();
    })
}

/// The directory the stack stands in.
pub(super) fn stack(ctx: &Ctx) -> Result<PathBuf, Box<Problem>> {
    project::directory(ctx)
        .ok_or_else(|| Box::new(crate::config::store::Failure::Nowhere.problem()))
}

/// The plugin that brings `over`, as it is installed, where it is.
pub(super) fn installed(ctx: &Ctx, over: &StartingOver) -> Result<Option<Installed>, Box<Problem>> {
    let register = crate::app::plugins::read(ctx)?;
    let mut installed = register.installed().iter();
    Ok(installed.find(|one| one.plugin == over.plugin).cloned())
}

/// The plugin that brings `over`, as it is installed.
///
/// # Errors
///
/// Where it is not.
fn brought(ctx: &Ctx, over: &StartingOver) -> Result<Installed, Box<Problem>> {
    installed(ctx, over)?.ok_or_else(|| {
        Box::new(refusing::not_started_over(
            &over.name,
            "the plugin that brings it is not installed",
        ))
    })
}

#[cfg(test)]
mod tests;
