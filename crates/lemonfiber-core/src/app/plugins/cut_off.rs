//! An install cut off between its start and the register, as by a kill or a power cut: its
//! containers may run, and may be started again by the engine, with nobody holding them and
//! nothing here describing them.
//!
//! It is found by the record an install keeps of itself until the register holds it, and by
//! that alone. An install holds a lock beside lemonfiber's own data for as long as it runs,
//! which the operating system lets go of however the run ends, so one still running is told
//! from one cut off without asking after a process. Where the filesystem keeps no lock, the
//! install writes so into the lock file, and what it left is refused rather than guessed at.

use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use super::writing::unwritable;
use super::UNRECORDED;
use crate::app::engine::first::stopped_alone;
use crate::app::{Ctx, ALREADY_WORKING};
use crate::error::codes::life::UNCLAIMED_RUNNING;
use crate::error::{Diagnose as _, Problem, Remedy, State as Severity};
use crate::plugin::Installed;
use crate::seed::{State, Wiring};
use crate::settings::before;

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
    installed: Installed,
    _lock: Option<File>,
}

/// Each install cut off before the register held it.
///
/// # Errors
///
/// Where a record of one cannot be read, or whether its install still runs cannot be told.
fn found(ctx: &Ctx) -> Result<Vec<CutOff>, Box<Problem>> {
    let kept = before::installing(ctx)
        .map_err(|why| Box::new(unread("a plugin", None, &why.to_string())))?;
    let mut found = Vec::new();
    for plugin in kept {
        let untold = |why: &str| Box::new(unread(&plugin, Some(&plugin), why));
        let standing = lock_of(ctx, &plugin).map_or(Standing::CutOff(None), |at| standing(&at));
        let lock = match standing {
            Standing::Runs => continue,
            Standing::Untold(why) => return Err(untold(&why)),
            Standing::CutOff(lock) => lock,
        };
        let recorded = before::recorded(ctx, &plugin).map_err(|why| untold(&why))?;
        let registered = super::read(ctx)?.holds(&plugin).is_some();
        found.extend(recorded.filter(|_| !registered).map(|installed| CutOff {
            installed,
            _lock: lock,
        }));
    }
    Ok(found)
}

/// Each install cut off before the register held it, every service of it that runs stopped,
/// but one the stack itself runs under that name, which a start writes anew; each said with
/// the command that installs it again. Nothing on a rehearsal.
///
/// # Errors
///
/// Where a record of one cannot be read, whether its install still runs cannot be told, or
/// one could not be stopped.
pub(crate) async fn stopped(ctx: &Ctx) -> Result<Vec<Wiring>, Box<Problem>> {
    if ctx.dry_run {
        return Ok(Vec::new());
    }
    let found = found(ctx)?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let manifest = ctx
        .stack
        .manifest()
        .map_err(|failure| Box::new(failure.problem()))?;
    let mut said = Vec::new();
    for one in &found {
        let installed = &one.installed;
        let services: Vec<String> = installed
            .services
            .iter()
            .map(|placed| placed.service.clone())
            .filter(|service| manifest.services.iter().all(|one| one.id != *service))
            .collect();
        stopped_alone(ctx, &services)
            .await
            .map_err(|why| Box::new(unstopped(installed, &why)))?;
        said.push(Wiring::settled(
            format!("{} kept stopped", named(installed)),
            State::LeftOff {
                reason: format!(
                    "its install was cut off before it was done, so nobody holds it for certain; \
                     {} installs it again",
                    command(installed)
                ),
            },
        ));
    }
    Ok(said)
}

/// What [`stopped`] says, a refusal of it said as one that did not come through.
pub(crate) async fn said(ctx: &Ctx) -> Vec<Wiring> {
    stopped(ctx).await.unwrap_or_else(|refused| {
        vec![Wiring::settled(
            "An install that was cut off kept stopped".to_owned(),
            State::Failed {
                detail: crate::app::engine::worded(&refused),
            },
        )]
    })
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
    format!("lemonfiber plugin install {source}")
}

/// An install of `called` whose record cannot be read, or that cannot be told to run or not,
/// as `why` says; `plugin` is what installs it again, where it is known.
fn unread(called: &str, plugin: Option<&str>, why: &str) -> Problem {
    let remedy = plugin.map_or_else(
        || Remedy::new("Let the account lemonfiber runs as read its own configuration"),
        |plugin| {
            Remedy::new("Install it again, which writes its record anew")
                .with_detail(format!("lemonfiber plugin install {plugin}"))
        },
    );
    Problem::new(
        UNRECORDED,
        format!("Whether an install of {called} was cut off could not be told"),
        "Nothing was started and nothing was changed. An install that was cut off may have left \
         a service running that nobody holds, and lemonfiber stops one before anything else.",
        remedy,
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
