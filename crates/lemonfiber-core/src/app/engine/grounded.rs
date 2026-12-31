//! Proving the data location is there before anything is started over it.
//!
//! An external drive or a network share is not mounted the instant a machine is
//! ready to run things, and Compose does not care: a bind mount whose source is
//! missing is a directory the engine creates, on whatever filesystem the mount point
//! happens to sit on — which is usually the system disk. The stack then starts
//! perfectly, files a library into it, and reports nothing wrong at all, while the
//! operator's real library is offline and their boot volume fills with a copy of it
//! that is orphaned the moment the drive comes back.
//!
//! The guard that watches for this *while the stack runs* has existed for a while
//! and was never asked before one started, so the one moment it could not help was
//! the moment a machine has just been switched on.
//!
//! **It waits before it refuses.** A drive three seconds behind the login and a
//! drive that is not plugged in at all look identical at the instant a start is asked
//! for, and refusing on the first reading would make every restart of a machine with
//! an external library a coin toss. So an absent location is looked for again, on the
//! interval the running guard uses, and only one that never turns up is reported.
//!
//! **There is not always the drive.** A drive may leave its mount point behind as an ordinary
//! directory, so where the location was mounted at the last good start is kept, and one that
//! lost that mount is treated as absent.
//!
//! A reading that could not be taken at all is not an absence. A permission error or
//! an interrupted call says nothing about whether the drive is there, and treating it
//! as a loss would stop a stack over a hiccup — the same judgement the running guard
//! makes, for the same reason.

use std::path::Path;
use std::time::Duration;

use crate::error::{Problem, Remedy, State};
use crate::plugin::Installed;
use crate::ports::filesystem::{Presence, Volume};
use crate::stack::compose::Action;

use super::super::Ctx;
use crate::error::codes::life::NO_DATA_LOCATION;

pub(crate) mod mounted;

/// How many times a start looks again for a location that is not there yet.
///
/// Counted rather than clocked, unlike the settle beside it, because what is being
/// waited on is not a stack this process started: there is no deadline to measure
/// against, only a number of looks worth taking before an absence is an absence.
/// Sixty of them at the interval below is two minutes — long enough for a drive that
/// spins up at login or a share still negotiating, and short enough that a start
/// against a location nobody is going to plug in reports rather than hangs.
pub(crate) const LOOKS: u32 = 60;

/// How long it leaves between two looks.
///
/// The interval the running guard uses, for the reason that one does: the check is a
/// stat, and taking it in a tight loop would spin a core to catch an event that
/// arrives in seconds at worst.
pub(crate) const AGAIN: Duration = Duration::from_secs(2);

/// Refuse to start over a data location that is not present, waiting first.
///
/// Only a start is held to it here, and a restart by [`over`]. Stopping and fetching need no
/// disk, and a teardown blocked because a drive had been unplugged would refuse to tidy up
/// after exactly the accident it is being run about.
///
/// A machine with no data location configured is held to nothing either: there is
/// nothing to prove present, and where one should be is setup's question.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render where the data location never
/// appeared, or where nobody asks for the start and the guard stopped the stack because it was
/// gone.
pub(crate) async fn grounded(ctx: &Ctx, action: &Action) -> Result<(), Box<Problem>> {
    waited(ctx, action, LOOKS, AGAIN).await?;
    if super::starts(action) {
        crate::app::boot::left_stopped(ctx).await
    } else {
        Ok(())
    }
}

/// The data location a start stands on: none where the engine runs on another machine, whose
/// drives are not this one's.
pub(crate) fn location(ctx: &Ctx) -> Option<&Path> {
    let here = !ctx.settings.docker.is_remote();
    ctx.settings.data_root.as_deref().filter(|_| here)
}

/// The same thing with the waiting spelled out, so a test can drive it without
/// sitting through two minutes of a real clock.
///
/// The budget is a count and an interval rather than a deadline for the reason
/// [`LOOKS`] gives, and both are arguments here for the reason the running guard's
/// interval is one: a wait that could only be exercised at its real length is a wait
/// nobody exercises.
async fn waited(
    ctx: &Ctx,
    action: &Action,
    looks: u32,
    again: Duration,
) -> Result<(), Box<Problem>> {
    if !super::starts(action) {
        return Ok(());
    }
    let Some(root) = location(ctx) else {
        return Ok(());
    };
    let Err(mut why) = present(ctx, root).await else {
        return Ok(());
    };
    ctx.narrator.say(&waiting_for(root)).await;
    for _ in 0..looks {
        tokio::time::sleep(again).await;
        match present(ctx, root).await {
            Ok(()) => return Ok(()),
            Err(still) => why = still,
        }
    }
    Err(why)
}

/// Refuse at once to start anything over a data location that is not there: for somebody
/// waiting for the answer, where a start that nobody waits for looks again for a while.
///
/// # Errors
///
/// As [`grounded`].
pub(crate) async fn once(ctx: &Ctx) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        Ok(())
    } else {
        now(ctx).await
    }
}

/// Whether the data location is there now, on a rehearsal as on any run.
async fn now(ctx: &Ctx) -> Result<(), Box<Problem>> {
    match location(ctx) {
        Some(root) => present(ctx, root).await,
        None => Ok(()),
    }
}

/// What [`over`] would answer a real run, for a rehearsal to say.
///
/// # Errors
///
/// As [`grounded`].
pub(crate) async fn would(ctx: &Ctx, services: &[String]) -> Result<(), Box<Problem>> {
    if mounted_by(ctx, services) {
        now(ctx).await
    } else {
        Ok(())
    }
}

/// [`once`], where one of `services` mounts the data location; nothing is asked where none
/// does.
///
/// # Errors
///
/// As [`grounded`].
pub(crate) async fn over(ctx: &Ctx, services: &[String]) -> Result<(), Box<Problem>> {
    if mounted_by(ctx, services) {
        once(ctx).await
    } else {
        Ok(())
    }
}

/// [`over`], looking again for as long as [`grounded`] does: for a run nobody waits for.
///
/// # Errors
///
/// As [`grounded`].
pub(crate) async fn over_in_time(ctx: &Ctx, services: &[String]) -> Result<(), Box<Problem>> {
    if mounted_by(ctx, services) {
        waited(ctx, &Action::Up, LOOKS, AGAIN).await
    } else {
        Ok(())
    }
}

/// [`over`], for each service `starting` answers true for of a plugin about to be installed
/// or updated, which nothing has recorded yet.
///
/// # Errors
///
/// As [`grounded`].
pub(crate) async fn over_a_plugin(
    ctx: &Ctx,
    installed: &Installed,
    starting: impl Fn(&String) -> bool,
) -> Result<(), Box<Problem>> {
    let overlaid = overlaid(ctx);
    let mounts = |placed: &crate::plugin::Placed| {
        placed.takes_data || overlaid.iter().any(|(one, _)| *one == placed.service)
    };
    if (installed.services.iter()).any(|placed| mounts(placed) && starting(&placed.service)) {
        once(ctx).await
    } else {
        Ok(())
    }
}

/// Whether one of `services` mounts the data location.
fn mounted_by(ctx: &Ctx, services: &[String]) -> bool {
    !mounting(ctx, services).is_empty()
}

/// Each of `services` that mounts the data location or anything beneath it, as an installed
/// plugin or the stack declares it and as the operator's overlay has it. One neither declares is
/// taken to.
pub(crate) fn mounting(ctx: &Ctx, services: &[String]) -> Vec<String> {
    let (declared, overlaid) = (declared(ctx), overlaid(ctx));
    let mounts = |id: &&String| {
        overlaid.iter().any(|(one, _)| one == *id) || declared(id.as_str()).unwrap_or(true)
    };
    services.iter().filter(mounts).cloned().collect()
}

/// Whether an installed plugin or the stack declares `service` and has it mount the data
/// location at `target`, or the operator's overlay has it mount that or anything beneath it
/// there.
pub(crate) fn given(ctx: &Ctx, service: &str, target: &Path) -> bool {
    let library = target == Path::new(crate::project::entry::LIBRARY_TARGET);
    (library && declared(ctx)(service).unwrap_or(false))
        || overlaid(ctx)
            .iter()
            .any(|(one, at)| one == service && at == target)
}

/// Each service the operator's overlay has mount the data location or anything beneath it, with
/// where that lands inside it.
pub(crate) fn overlaid(ctx: &Ctx) -> Vec<(String, std::path::PathBuf)> {
    let env = ctx.settings.env_file.as_deref();
    let Some((root, over)) = location(ctx).zip(crate::overlay::written(env)) else {
        return Vec::new();
    };
    let text = std::fs::read_to_string(over).unwrap_or_default();
    let settings = env.and_then(|env| crate::config::store::read(env).ok());
    let set = |name: &str| settings.as_ref()?.get(name).map(str::to_owned);
    crate::project::overlay::over(&text, root, &set)
}

/// Whether a service mounts the data location, as an installed plugin or the stack declares
/// it, nothing for one neither declares.
fn declared(ctx: &Ctx) -> impl Fn(&str) -> Option<bool> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let manifest = ctx.stack.manifest().ok();
    move |id| {
        let brought = (register.installed().iter())
            .flat_map(|one| &one.services)
            .find(|placed| placed.service == id)
            .map(|placed| placed.takes_data);
        let shipped = (manifest.iter())
            .flat_map(|manifest| &manifest.services)
            .find(|service| service.id == id)
            .map(|service| service.takes_data);
        brought.or(shipped)
    }
}

/// What is said while a location that is not there is looked for again.
pub(crate) fn waiting_for(root: &Path) -> String {
    format!("waiting for the data location {} to appear", root.display())
}

/// The volume a location on another machine is taken to be on, which nothing here can look at.
pub(crate) const ELSEWHERE: u64 = 0;

/// Where a data location stands at one look.
pub(crate) enum Standing {
    /// There, on this volume.
    On(u64),
    /// This machine does not say.
    Unsaid,
    /// Not there, or left behind by the mount it was on, and why it counts as neither.
    Away(Box<Problem>),
}

/// Where the location `root` stands now, as `volume` finds it.
pub(crate) async fn standing(ctx: &Ctx, volume: &dyn Volume, root: &Path) -> Standing {
    if ctx.settings.docker.is_remote() {
        return Standing::On(ELSEWHERE);
    }
    let found = volume.presence(root).await;
    if matches!(found, Presence::Gone) {
        return Standing::Away(Box::new(never_appeared(root)));
    }
    match (mounted::strayed(ctx, root).await, found) {
        (Some(strayed), _) => Standing::Away(Box::new(left_behind(root, &strayed))),
        (None, Presence::On(volume)) => Standing::On(volume),
        (None, _) => Standing::Unsaid,
    }
}

/// Whether the location is there now, or at least readable enough not to be an absence, and
/// not left behind by the mount it was on.
async fn present(ctx: &Ctx, root: &Path) -> Result<(), Box<Problem>> {
    match standing(ctx, ctx.seams.volume.as_ref(), root).await {
        Standing::Away(why) => Err(why),
        Standing::On(_) | Standing::Unsaid => Ok(()),
    }
}

/// What to tell an operator whose data location never turned up.
///
/// It names what starting anyway would have done rather than only what did not
/// happen: an operator told a start was refused wants to know why that is the
/// kindness rather than the obstruction, and "a second library on the system disk" is
/// the sentence that says so.
pub(super) fn never_appeared(root: &Path) -> Problem {
    Problem::new(
        NO_DATA_LOCATION,
        format!("The data location {} is not there", root.display()),
        "Nothing was started. Starting over a location that is not mounted does not fail — the \
         engine makes the directory on whatever is underneath the mount point, which is usually \
         the system disk, and the stack then files a second library into it while the real one \
         is offline.",
        Remedy::new("Connect the drive or mount holding the data location, then start again")
            .with_detail(
                "If the location has moved for good, run setup and choose where it is now",
            ),
    )
    .in_state(State::Guided)
}

/// What to tell an operator whose data location is there and is not on the mount it was on.
fn left_behind(root: &Path, strayed: &mounted::Strayed) -> Problem {
    let root = root.display();
    Problem::new(
        NO_DATA_LOCATION,
        format!("The data location {root} is not on the drive it was on"),
        format!(
            "Nothing was started. At the last good start it was on {}, and it is now on {}, \
             which is what a drive that is not connected leaves behind. Starting over it would \
             file a second library on that disk while the real one is offline.",
            strayed.was.display(),
            strayed.now.display()
        ),
        Remedy::new("Connect the drive or mount holding the data location, then start again"),
    )
    .or_try(Remedy::new(
        "Where the drive is connected and shows up under another name, move the folder that has \
         its old name out of the way, then connect the drive again",
    ))
    .or_try(
        Remedy::new("Name the location again, where you moved the data there on purpose")
            .with_detail(format!(
                "{} config set DATA_ROOT {}",
                crate::PRODUCT,
                crate::shell::typed(&root.to_string(), crate::platform::HOST_OS)
            )),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
