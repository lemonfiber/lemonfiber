//! What the last restores put back that has not been healthy since. Until it has, the backup made
//! first is passed over where older ones are pruned.
//!
//! | A look sees | What it does |
//! |-------------|--------------|
//! | a service healthy, or one that declares no check run as long as a start waits | waits for it no more |
//! | a service the last start did not ask for, nor the one before the restore | waits for it no more, after a start |
//! | nothing left to wait for | counts that backup as an ordinary one again |

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::app::{record, Ctx};
use crate::backup::run::{ran_last, spared};
use crate::docker::{Service, State};
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{AwaitedRestore, KeptFirst, SinceRestore};
use crate::platform::Environment;

/// One restore, for as long as some of what it put back has not been healthy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Awaited {
    /// When it was.
    at: Instant,
    /// Whether every part of it is in place.
    landed: bool,
    /// The name of the backup made first, where one was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backup: Option<String>,
    /// Whether it was of everything, so the backups made before lemonfiber was removed count
    /// again once it has been healthy.
    is_whole: bool,
    /// Each service it put back that has not been healthy since.
    services: BTreeMap<String, Waited>,
}

/// One service waited for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Waited {
    /// Whether the last start before the restore asked for it.
    ran: bool,
    /// Since when it was seen running, where it declares no check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    since: Option<Instant>,
}

/// What a restore puts back and what is kept of what it replaces.
#[derive(Debug, Clone, Copy)]
pub(super) struct Restoring<'a> {
    /// The service of each directory it puts back.
    pub(super) services: &'a [String],
    /// The name of the backup made first, where one was.
    pub(super) backup: Option<&'a str>,
    /// Whether it is of everything.
    pub(super) is_whole: bool,
}

/// Note what `restoring` puts back, before any of it is in place, and answer whether its own
/// backup is the protected one: not where an earlier restore is still waiting for all of it, whose
/// backup holds the last state anybody saw working.
///
/// # Errors
///
/// Returns the refusal where it could not be written.
pub(super) fn noted(ctx: &Ctx, restoring: &Restoring<'_>) -> Result<bool, Box<Problem>> {
    let mut all = loaded(ctx)?;
    if restoring.services.is_empty() {
        return Ok(false);
    }
    let ran: BTreeSet<String> = ran_last(ctx).into_iter().collect();
    let waited = |name: &String| {
        let ran = ran.contains(name);
        (name.clone(), Waited { ran, since: None })
    };
    let at = ctx.stamp();
    let earlier = covering(&all, restoring.services);
    let backup = restoring.backup.filter(|_| earlier.is_none());
    all.push(Awaited {
        at,
        landed: false,
        backup: backup.map(str::to_owned),
        is_whole: restoring.is_whole,
        services: restoring.services.iter().map(waited).collect(),
    });
    written(ctx, &all)?;
    Ok(backup.is_some())
}

/// The path of the backup an earlier restore still waiting for every one of `services` made
/// first, where one is.
pub(super) fn protected_for(ctx: &Ctx, services: &[String]) -> Option<String> {
    let all = loaded(ctx).unwrap_or_default();
    let name = covering(&all, services)?;
    let archives = ctx.archives.as_ref()?;
    Some(archives.paths.backups().join(name).display().to_string())
}

/// The backup of the earliest of `all` that still waits for every one of `services`.
fn covering(all: &[Awaited], services: &[String]) -> Option<String> {
    let covers = |one: &&Awaited| services.iter().all(|name| one.services.contains_key(name));
    let mut covering = all.iter().filter(covers).filter(|_| !services.is_empty());
    covering.find_map(|one| one.backup.clone())
}

/// The restore noted last is in place; where it `is_whole` and put back no service's files, the
/// backups made before lemonfiber was removed count again at once.
pub(super) fn landed(ctx: &Ctx, is_whole: bool) {
    let mut all = loaded(ctx).unwrap_or_default();
    let is_waited = all.last().is_some_and(|last| !last.landed);
    for one in &mut all {
        one.landed = true;
    }
    if is_waited {
        let _ = written(ctx, &all);
    } else if is_whole {
        counted_again(ctx);
    }
}

/// The restore noted last was turned back, so nothing of it is waited for.
pub(super) fn returned(ctx: &Ctx) {
    let mut all = loaded(ctx).unwrap_or_default();
    all.retain(|one| one.landed);
    let _ = written(ctx, &all);
}

/// The name of each backup that is passed over where older ones are pruned, for a restore whose
/// services have not been healthy since.
///
/// # Errors
///
/// Where which they are cannot be read, so none is known to be spare.
pub(crate) fn protected(ctx: &Ctx) -> Result<Vec<String>, Box<Problem>> {
    let all = loaded(ctx)?;
    Ok(all.into_iter().filter_map(|one| one.backup).collect())
}

/// What `services`, as they were found now, come to for what the last restores put back; nothing
/// where nothing is waited for. After a start, whose `is_start` says so, one that nothing asks for
/// is not waited for either.
///
/// Nothing is changed on a run that only rehearses.
pub(crate) fn looked(ctx: &Ctx, services: &[Service], is_start: bool) -> Option<SinceRestore> {
    let before = loaded(ctx).ok()?;
    if before.is_empty() {
        return None;
    }
    let now = ctx.stamp();
    let asked: BTreeSet<String> = ran_last(ctx).into_iter().collect();
    let mut since = SinceRestore::default();
    let mut left = Vec::new();
    for mut one in before.clone() {
        one.services.retain(|name, waited| {
            let is_asked = !is_start || waited.ran || asked.contains(name);
            let found = services.iter().find(|service| service.id == *name);
            is_asked && !found.is_some_and(|found| is_well(ctx, found.state, waited, now))
        });
        if one.services.is_empty() {
            if one.is_whole && !ctx.dry_run {
                counted_again(ctx);
            }
            since
                .ordinary_again
                .extend(path_of(ctx, one.backup.as_deref()));
        } else {
            left.push(one);
        }
    }
    if left != before && !ctx.dry_run {
        let _ = written(ctx, &left);
    }
    since.awaiting = left.iter().map(|one| one.said(ctx)).collect();
    Some(since)
}

/// Each restore some of whose services have not been healthy since, as it was noted last.
///
/// # Errors
///
/// Where that cannot be read.
pub(crate) fn standing(ctx: &Ctx) -> Result<Vec<AwaitedRestore>, Box<Problem>> {
    Ok(loaded(ctx)?.iter().map(|one| one.said(ctx)).collect())
}

/// Whether a service found in `state` at `now` has been healthy: one that declares no check once it
/// has run for as long as a start waits, `waited` noting since when.
fn is_well(ctx: &Ctx, state: State, waited: &mut Waited, now: Instant) -> bool {
    match state {
        State::Healthy | State::HostManaged => true,
        State::Running => {
            let since = *waited.since.get_or_insert(now);
            now.seconds().saturating_sub(since.seconds()) >= ctx.patience.as_secs()
        }
        _ => {
            waited.since = None;
            false
        }
    }
}

impl Awaited {
    /// This restore as an answer names it.
    fn said(&self, ctx: &Ctx) -> AwaitedRestore {
        let kept = self.backup.as_deref();
        AwaitedRestore {
            restored_at: self.at,
            services: self.services.keys().cloned().collect(),
            kept_first: kept.and_then(|name| first(ctx, name, true)),
        }
    }
}

/// The backup `name` as an answer names it, where it is there still.
pub(super) fn first(ctx: &Ctx, name: &str, is_protected: bool) -> Option<KeptFirst> {
    let path = ctx.archives.as_ref()?.paths.backups().join(name);
    let bytes = std::fs::metadata(&path).ok()?.len();
    Some(KeptFirst {
        puts_back: puts_back(ctx.environment, &path),
        path: path.display().to_string(),
        bytes,
        is_protected,
    })
}

/// The command that puts the archive at `path` back, quoted for the shell of `environment`.
fn puts_back(environment: Environment, path: &Path) -> String {
    let path = path.display().to_string();
    let typed = match environment {
        Environment::Windows => crate::shell::powershell(&path),
        _ => crate::shell::posix(&path),
    };
    format!("lemonfiber restore {typed}")
}

/// The path of the backup `name`, where there is one.
fn path_of(ctx: &Ctx, name: Option<&str>) -> Option<String> {
    let path = ctx.archives.as_ref()?.paths.backups().join(name?);
    Some(path.display().to_string())
}

/// The backups made before lemonfiber was removed count again.
fn counted_again(ctx: &Ctx) {
    if let Some(archives) = &ctx.archives {
        spared::settled(&archives.paths.backups());
    }
}

/// What is waited for, as it is written down.
///
/// # Errors
///
/// Returns the refusal where it is there and cannot be read.
fn loaded(ctx: &Ctx) -> Result<Vec<Awaited>, Box<Problem>> {
    let at = ctx.archives.as_ref().map(|kept| kept.paths.awaited());
    record::read(at.as_deref())
}

/// Write down that `all` is waited for; nothing is kept where nothing is.
fn written(ctx: &Ctx, all: &Vec<Awaited>) -> Result<(), Box<Problem>> {
    let at = ctx.archives.as_ref().map(|kept| kept.paths.awaited());
    if let (true, Some(at)) = (all.is_empty(), &at) {
        let _ = std::fs::remove_file(at);
        return Ok(());
    }
    record::keep(at.as_deref(), all)
}

#[cfg(test)]
mod tests;
