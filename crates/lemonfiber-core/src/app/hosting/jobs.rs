//! The jobs lemonfiber put on this machine, read from the machine's own service manager and
//! not from the settings, so one is found where those are gone.
//!
//! Every installation of lemonfiber on a machine installs its jobs under the same names.
//! Whose a job is, is told by the directory its definition writes to.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::platform::Environment;
use crate::ports::hosting::Held;

use super::Hostable;

/// One job of lemonfiber's this machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Job {
    /// The name it is installed under.
    pub(crate) name: String,
    /// What it does.
    pub(crate) what: String,
    /// Why it is left alone, where it is not this installation's.
    pub(crate) elsewhere: Option<String>,
}

impl Job {
    /// Whether this installation put it there.
    pub(crate) const fn ours(&self) -> bool {
        self.elsewhere.is_none()
    }

    /// Whether it starts the stack or a service of it.
    pub(crate) fn starts(&self) -> bool {
        self.name == Hostable::Boot.name() || crate::scheduled::service_of(&self.name).is_some()
    }

    /// The command that takes it off this machine.
    pub(crate) fn by_hand(&self) -> String {
        by_hand(&self.name)
    }
}

/// The command that takes the job called `name` off this machine.
fn by_hand(name: &str) -> String {
    format!("lemonfiber hosting remove {name}")
}

/// Every job of lemonfiber's this machine holds, this installation's and any other's.
///
/// # Errors
///
/// Why they cannot be read, in the manager's own words.
pub(crate) async fn standing(ctx: &Ctx) -> Result<Vec<Job>, String> {
    let hosting = &ctx.seams.hosting;
    let names = hosting.installed().await;
    let mut jobs = Vec::new();
    for name in names.map_err(|failure| failure.to_string())? {
        let Some(what) = does(&name) else {
            continue;
        };
        let held = hosting.standing(&name).await;
        let output = held.unwrap_or_else(|_| Held::absent()).output;
        jobs.push(Job {
            elsewhere: elsewhere(ctx, &name, output.as_deref()).await,
            name,
            what,
        });
    }
    Ok(jobs)
}

/// Take the job called `name` off this machine.
///
/// # Errors
///
/// Why it would not go, in the manager's own words.
pub(crate) async fn taken_off(ctx: &Ctx, name: &str) -> Result<(), String> {
    let taken = ctx.seams.hosting.withdraw(name).await;
    taken.map(drop).map_err(|failure| failure.to_string())
}

/// What the job called `name` does, or nothing where lemonfiber installs none under it.
fn does(name: &str) -> Option<String> {
    Hostable::named(name)
        .map(|what| what.guarantees().to_owned())
        .or_else(|| crate::scheduled::service_of(name).map(crate::scheduled::guarantees))
}

/// Why the job called `name`, whose definition writes to `output`, is not this
/// installation's to take off, or nothing where it is.
async fn elsewhere(ctx: &Ctx, name: &str, output: Option<&Path>) -> Option<String> {
    let stays = format!("so it stays; {} takes it off", by_hand(name));
    let Some(writes) = output.and_then(Path::parent) else {
        return Some(format!(
            "its definition does not say which installation of lemonfiber it is of, {stays}"
        ));
    };
    let its = writes.parent().unwrap_or(writes).display();
    let Some(own) = own(ctx) else {
        return Some(format!(
            "it is of the installation of lemonfiber that keeps its data in {its}, and this run \
             could not confirm where its own is, {stays}"
        ));
    };
    if same(ctx, writes, &own).await {
        return None;
    }
    Some(format!(
        "it is of the installation of lemonfiber that keeps its data in {its}, not of this one, \
         {stays}"
    ))
}

/// The directory this installation's jobs write to, where this run knows it.
fn own(ctx: &Ctx) -> Option<PathBuf> {
    ctx.settings
        .hosted
        .clone()
        .or_else(|| Some(ctx.archives.as_ref()?.paths.hosted()))
}

/// Whether two paths are one directory, whichever way each is written.
async fn same(ctx: &Ctx, one: &Path, other: &Path) -> bool {
    let (one, other) = (resolved(ctx, one).await, resolved(ctx, other).await);
    if ctx.environment == Environment::Windows {
        let folded = |path: PathBuf| PathBuf::from(path.to_string_lossy().to_lowercase());
        return folded(one) == folded(other);
    }
    one == other
}

/// `path` with every link in the part of it that is there followed.
async fn resolved(ctx: &Ctx, path: &Path) -> PathBuf {
    let mut resolved = path.to_path_buf();
    for ancestor in path.ancestors() {
        if let Ok(real) = ctx.seams.filesystem.canonicalize(ancestor).await {
            resolved = real.join(path.strip_prefix(ancestor).unwrap_or(path));
            break;
        }
    }
    resolved
}

#[cfg(test)]
mod tests;
