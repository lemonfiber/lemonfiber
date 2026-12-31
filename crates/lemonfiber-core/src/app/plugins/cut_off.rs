//! An install cut off between its start and the register, as by a kill or a power cut: its
//! containers may run, and may be started again by the engine, with nobody holding them and
//! nothing here describing them.
//!
//! It is found by the record an install keeps of itself until the register holds it, and by
//! that alone. An install holds a lock beside lemonfiber's own data for as long as it runs,
//! which the operating system lets go of however the run ends, so one still running is told
//! from one cut off without asking after a process. Where the filesystem keeps no lock, the
//! install writes so into the lock file, and what it left is refused rather than guessed at.

use std::collections::BTreeSet;
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use super::writing::unwritable;
use super::UNRECORDED;
use crate::app::engine::first::stopped_alone;
use crate::app::{Ctx, ALREADY_WORKING};
use crate::error::codes::life::UNCLAIMED_RUNNING;
use crate::error::{Problem, Remedy, State as Severity};
use crate::plugin::Installed;
use crate::seed::{State, Wiring};
use crate::settings::before::{self, Begun};

pub(crate) mod moving;

/// What the lock of an install is named for, after its plugin's id.
const LOCK: &str = "lock";

/// The lock an install of one plugin holds for as long as this lives.
#[derive(Debug)]
pub(super) struct Running {
    /// Nothing where this machine keeps no data of lemonfiber's.
    _lock: Option<File>,
}

/// Where the lock of an install of `plugin` is, where this machine keeps lemonfiber's data.
fn lock_of(ctx: &Ctx, plugin: &str) -> Option<PathBuf> {
    crate::app::targets::layout(ctx)
        .map(|paths| paths.installing().join(format!("{plugin}.{LOCK}")))
}

/// The lock of an install of `plugin`, held once nothing else here holds it.
///
/// # Errors
///
/// Where it cannot be made or written, or another install of the plugin holds it for longer
/// than a restart is waited on.
pub(super) async fn running(ctx: &Ctx, plugin: &str) -> Result<Running, Box<Problem>> {
    let Some(at) = lock_of(ctx, plugin) else {
        return Ok(Running { _lock: None });
    };
    let unwritten = |why: std::io::Error| Box::new(unwritable(&at, &why.to_string()));
    let file = opened(&at).map_err(unwritten)?;
    let mut asked = file.try_lock();
    if matches!(asked, Err(TryLockError::WouldBlock)) {
        asked = crate::patience::RESTART
            .until(
                || std::future::ready(file.try_lock()),
                |asked| !matches!(asked, Err(TryLockError::WouldBlock)),
            )
            .await;
    }
    if matches!(asked, Err(TryLockError::WouldBlock)) {
        return Err(Box::new(underway(plugin)));
    }
    let keeps = asked.is_ok() && matches!(standing(&at), Standing::Runs);
    noted(&file, keeps).map_err(unwritten)?;
    Ok(Running { _lock: Some(file) })
}

/// What the lock file holds where the filesystem it is on keeps no lock, so that nothing there
/// tells an install that runs from one cut off.
const UNKEPT: &[u8] = b"no lock is kept here";

/// Whether the filesystem `file` is on `keeps` the lock taken on it, written into it.
fn noted(file: &File, keeps: bool) -> std::io::Result<()> {
    file.set_len(0)?;
    if keeps {
        return Ok(());
    }
    let mut file = file;
    file.write_all(UNKEPT)
}

/// The lock file at `at`, made where it is not there.
fn opened(at: &Path) -> std::io::Result<File> {
    lemonfiber_platform::fs::private_directory(crate::within::directory_of(at), true)?;
    lemonfiber_platform::fs::owner_only(File::options().create(true).truncate(false).write(true))
        .open(at)
}

/// Whether the install a record was kept by still runs.
enum Standing {
    /// It does.
    Runs,
    /// It does not, and none can begin while this is held, where it left a lock to hold.
    CutOff(Option<File>),
    /// Nothing here can tell, and why.
    Untold(String),
}

/// How the install whose lock is at `at` stands: one that left no lock file kept none, and one
/// on a filesystem that keeps no lock is not told.
fn standing(at: &Path) -> Standing {
    match shared(at) {
        Ok(standing) => standing,
        Err(why) if why.kind() == ErrorKind::NotFound => Standing::CutOff(None),
        Err(why) if why.kind() == ErrorKind::WouldBlock => Standing::Runs,
        Err(why) => Standing::Untold(why.to_string()),
    }
}

/// How the install whose lock is at `at` stands once the lock is taken beside whoever else only
/// asks: cut off, or not told where the file says that no lock is kept.
///
/// # Errors
///
/// Where the lock is not there, is held, or cannot be opened, taken or read.
fn shared(at: &Path) -> std::io::Result<Standing> {
    let mut file = File::open(at)?;
    file.try_lock_shared()?;
    let mut holds = Vec::new();
    file.read_to_end(&mut holds)?;
    Ok(if holds.is_empty() {
        Standing::CutOff(Some(file))
    } else {
        Standing::Untold("lemonfiber's data is on a filesystem that keeps no lock".to_owned())
    })
}

/// One install cut off, and what keeps another from beginning while it is stopped.
struct CutOff {
    begun: Begun,
    _lock: Option<File>,
}

/// Each install cut off before the register held it.
///
/// # Errors
///
/// Where a record of one cannot be read, or whether its install still runs cannot be told.
fn found(ctx: &Ctx) -> Result<Vec<CutOff>, Box<Problem>> {
    let begun = |plugin: &str| {
        lock_of(ctx, plugin).is_some_and(|at| matches!(standing(&at), Standing::Runs))
    };
    let kept = before::kept_again(ctx, &begun)
        .and_then(|()| before::installing(ctx))
        .map_err(|why| Box::new(unread("a plugin", &readable(), &why.to_string())))?;
    let mut found = Vec::new();
    for plugin in kept {
        let untold = |why: &str| Box::new(unread(&plugin, &again(ctx, &plugin), why));
        let standing = lock_of(ctx, &plugin).map_or(Standing::CutOff(None), |at| standing(&at));
        let lock = match standing {
            Standing::Runs => continue,
            Standing::Untold(why) => return Err(untold(&why)),
            Standing::CutOff(lock) => lock,
        };
        let recorded = before::begun(ctx, &plugin).map_err(|why| untold(&why))?;
        let registered = super::read(ctx)?.holds(&plugin).is_some();
        found.extend(
            recorded
                .filter(|_| !registered)
                .map(|begun| CutOff { begun, _lock: lock }),
        );
    }
    Ok(found)
}

/// Each service of an install that was begun and that the register does not hold: each its
/// record names, and the one named for its plugin, where the record does not read too.
pub(crate) fn unfinished(ctx: &Ctx) -> BTreeSet<String> {
    let begun = before::installing(ctx).unwrap_or_default();
    if begun.is_empty() {
        return BTreeSet::new();
    }
    let register = super::read_or_empty(ctx);
    begun
        .into_iter()
        .filter(|plugin| register.holds(plugin).is_none())
        .flat_map(|plugin| {
            let recorded = before::recorded(ctx, &plugin).ok().flatten();
            let services = recorded.into_iter().flat_map(|one| one.services);
            services.map(|placed| placed.service).chain([plugin])
        })
        .collect()
}

/// Each install cut off before the register held it, every service of it that runs stopped,
/// whatever the stack calls its own; each said with the command that installs it again. One that
/// was moving in place of a service is undone instead where the new one never ran, the service
/// from before running on ([`moving`]). Nothing on a rehearsal.
///
/// # Errors
///
/// Where a record of one cannot be read, whether its install still runs cannot be told, or
/// one could not be stopped.
pub(crate) async fn stopped(ctx: &Ctx) -> Result<Vec<Wiring>, Box<Problem>> {
    if ctx.dry_run {
        return Ok(Vec::new());
    }
    let mut said = Vec::new();
    for one in &found(ctx)? {
        let installed = &one.begun.installed;
        let met = moving::met(ctx, &one.begun)
            .await
            .map_err(|why| Box::new(unstopped(installed, &why)))?;
        if met == moving::Met::Back {
            continue;
        }
        let services: Vec<String> = installed
            .services
            .iter()
            .map(|placed| placed.service.clone())
            .collect();
        stopped_alone(ctx, &services)
            .await
            .map_err(|why| Box::new(unstopped(installed, &why)))?;
        said.push(Wiring::settled(
            format!("{} kept stopped", named(installed)),
            State::LeftOff {
                reason: if met == moving::Met::Waits {
                    waits(installed)
                } else {
                    format!(
                        "its install was cut off before it was done, so nobody holds it for \
                         certain; {} installs it again",
                        command(installed)
                    )
                },
            },
        ));
    }
    Ok(said)
}

/// Why `installed`, whose move over the stack's own service was cut off, stays stopped, and both
/// ways on.
fn waits(installed: &Installed) -> String {
    let at = installed.installed_at.unwrap_or_default().to_string();
    format!(
        "its move into a plugin was cut off, and the new one ran over its data or nothing tells \
         which of the two stands there; {} finishes the move, and {} undo {} goes back to the one \
         from before, with its data as it is now",
        command(installed),
        crate::PRODUCT,
        crate::shell::typed(&at, crate::platform::HOST_OS)
    )
}

/// What [`stopped`] says, each move it undid with it, and a refusal of it said as one that did
/// not come through.
pub(crate) async fn said(ctx: &Ctx) -> Vec<Wiring> {
    let stopped = stopped(ctx).await;
    let mut said = stopped.unwrap_or_else(|refused| {
        vec![Wiring::settled(
            "An install that was cut off kept stopped".to_owned(),
            State::Failed {
                detail: crate::app::engine::worded(&refused),
            },
        )]
    });
    said.extend(moving::told(ctx));
    said
}

/// What `installed` calls itself, or its id where it says nothing.
fn named(installed: &Installed) -> &str {
    installed.name.as_deref().unwrap_or(&installed.plugin)
}

/// The command that installs `installed` again: by its name where a catalogue vouched for it
/// or it names no source, and from its source otherwise.
fn command(installed: &Installed) -> String {
    let source = if installed.from.is_empty() || !installed.signed.is_empty() {
        &installed.plugin
    } else {
        &installed.from
    };
    installing(source)
}

/// The command that installs from `source`, as this machine's shell is typed it.
fn installing(source: &str) -> String {
    let source = crate::shell::typed(source, crate::platform::HOST_OS);
    format!("lemonfiber plugin install {source}")
}

/// What lets lemonfiber read the records it keeps itself.
fn readable() -> Remedy {
    Remedy::new("Let the account lemonfiber runs as read its own configuration")
}

/// What writes the record of `plugin` anew: installing it again, from where its record says it
/// came from, or by its name where this build carries it; the command where either is known.
fn again(ctx: &Ctx, plugin: &str) -> Remedy {
    let recorded = before::recorded(ctx, plugin).ok().flatten();
    let carried = lemonfiber_bundled::PINNED
        .iter()
        .any(|one| one.first_party.plugin == plugin);
    let known = recorded
        .as_ref()
        .map(command)
        .or_else(|| carried.then(|| installing(plugin)));
    let remedy = Remedy::new(
        "Install it again from where you installed it before, which writes its record anew",
    );
    match known {
        Some(command) => remedy.with_detail(command),
        None => remedy,
    }
}

/// An install of `called` whose record cannot be read, or that cannot be told to run or not,
/// as `why` says, with what puts that right as `remedy`.
fn unread(called: &str, remedy: &Remedy, why: &str) -> Problem {
    Problem::new(
        UNRECORDED,
        format!("Whether an install of {called} was cut off could not be told"),
        "Nothing was started and nothing was changed. An install that was cut off may have left \
         a service running that nobody holds, and lemonfiber stops one before anything else.",
        remedy.clone(),
    )
    .in_state(Severity::Guided)
    .with_detail(why.to_owned())
}

/// `installed`, cut off and not stopped, as `why` says.
fn unstopped(installed: &Installed, why: &str) -> Problem {
    Problem::new(
        UNCLAIMED_RUNNING,
        format!(
            "{}, whose install was cut off, could not be stopped",
            named(installed)
        ),
        "A part nobody holds answers whoever on this machine reaches it first, and stopping it \
         failed, so it may still be running. Nothing else was started.",
        Remedy::new("Stop its containers yourself, or install it again")
            .with_detail(command(installed)),
    )
    .with_detail(why.to_owned())
}

/// Another install of `plugin` still runs.
fn underway(plugin: &str) -> Problem {
    Problem::new(
        ALREADY_WORKING,
        format!("Another run is installing {plugin}"),
        "Nothing was installed and nothing was written: two installs of one plugin would write \
         over each other.",
        Remedy::new("Wait for that install to end, then see whether the plugin is installed")
            .with_detail("lemonfiber plugin installed"),
    )
    .in_state(Severity::Guided)
}

#[cfg(test)]
mod tests;
