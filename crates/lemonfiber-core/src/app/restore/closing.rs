//! A stream guard a restore put back, left holding nothing to enforce: what the archive holds
//! is what it enforced when the backup was taken, which refuses no key made since. It lets
//! nobody in until the next start hands it what it enforces now.
//!
//! One the operator declared unmanaged keeps what the archive held, since nothing here would
//! hand it anything.

use std::path::{Path, PathBuf};

use lemonfiber_contract::capabilities::stream::guard;

use crate::app::Ctx;
use crate::backup::{Grounds, Scope};
use crate::error::Problem;
use crate::plugin::Placed;
use crate::ports::filesystem::Lying;

/// Refuse a restore of `scope` that could not leave a stream guard here holding nothing: where,
/// beneath the guard's own directory in `grounds`, a directory on the way to what it enforces is
/// a link, which is not followed.
///
/// # Errors
///
/// The refusal, naming the first such directory.
pub(super) fn unlinked(ctx: &Ctx, grounds: &Grounds, scope: &Scope) -> Result<(), Box<Problem>> {
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    let unmanaged = unmanaged(ctx);
    let placed = register.installed().iter().flat_map(|one| &one.services);
    let refusal = placed
        .filter(|one| guards(one) && restored(scope, one))
        .filter(|one| !crate::unmanaged::covers(&unmanaged, &one.service))
        .find_map(|one| {
            let mut kept = rebuilt(grounds, one);
            let at = kept.find_map(|(own, at)| linked(ctx, &own, &at))?;
            Some(super::refusals::linked(&one.service, &at))
        });
    refusal.map_or(Ok(()), |refusal| Err(Box::new(refusal)))
}

/// The first directory between `own`, a service's own, and the file `at` that is a link.
fn linked(ctx: &Ctx, own: &Path, at: &Path) -> Option<PathBuf> {
    let way = at.parent()?.strip_prefix(own).ok()?;
    let mut here = own.to_path_buf();
    way.components().find_map(|step| {
        here.push(step);
        let escapes = ctx.seams.confined.lies(&here, own) == Lying::Escaped;
        escapes.then(|| here.clone())
    })
}

/// Where `one` keeps each path it says it rebuilds beneath `grounds`, with its own directory
/// that is in.
fn rebuilt<'a>(
    grounds: &'a Grounds,
    one: &'a Placed,
) -> impl Iterator<Item = (PathBuf, PathBuf)> + 'a {
    let paths = one.fields.rebuilt.iter();
    paths
        .filter(|path| lemonfiber_manifest::container::is_source(path))
        .map(|path| grounds.kept(&one.service, &one.fields.mount, path))
}

/// Each service the operator declared unmanaged, in the settings of `ctx` and in those on disk.
fn unmanaged(ctx: &Ctx) -> Vec<(String, String)> {
    let mut unmanaged = ctx.settings.unmanaged.clone();
    if let Some(file) = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|env| crate::config::store::read(env).ok())
    {
        unmanaged.extend(crate::config::unmanaged_from_env(&file));
    }
    unmanaged
}

/// Take away what each stream guard a restore of `scope` put back beneath `grounds` rebuilds
/// once it is handed what it enforces, saying aloud which guard lets nobody in until then.
/// Read off what is installed and declared unmanaged as the restore left it.
pub(super) async fn closed(ctx: &Ctx, grounds: &Grounds, scope: &Scope) {
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    let unmanaged = unmanaged(ctx);
    let placed = register.installed().iter().flat_map(|one| &one.services);
    for one in placed.filter(|one| guards(one) && restored(scope, one)) {
        let theirs = crate::unmanaged::covers(&unmanaged, &one.service);
        if let Some(said) = held(ctx, grounds, one, theirs) {
            ctx.narrator.say(&said).await;
        }
    }
}

/// Whether a plugin here brings a stream guard, or which plugins are here cannot be read.
pub(super) fn guarded(ctx: &Ctx) -> bool {
    crate::app::plugins::read(ctx).map_or(true, |register| {
        let mut placed = register.installed().iter().flat_map(|one| &one.services);
        placed.any(guards)
    })
}

/// Whether `placed` could be the stream guard.
pub(crate) fn guards(placed: &Placed) -> bool {
    placed.provides.iter().any(|one| one == guard::CAPABILITY)
}

/// Whether a restore of `scope` put the files of `placed` back.
fn restored(scope: &Scope, placed: &Placed) -> bool {
    match scope {
        Scope::WholeStack => true,
        Scope::Service { name } => name == &placed.service,
        Scope::Existing { .. } => false,
    }
}

/// What is to be said of the guard `one` once what it rebuilds beneath `grounds` was taken
/// away, or left where it is `theirs`: nothing of one that is not and names nothing it
/// rebuilds.
fn held(ctx: &Ctx, grounds: &Grounds, one: &Placed, theirs: bool) -> Option<String> {
    let confined = &ctx.seams.confined;
    let name = &one.service;
    if theirs {
        let there =
            rebuilt(grounds, one).any(|(own, at)| confined.lies(&at, &own) != Lying::Absent);
        let nothing = if !there && !one.fields.rebuilt.is_empty() {
            ". The backup held nothing for it to enforce, so it lets nobody in until you hand it \
             that"
        } else {
            ""
        };
        return Some(format!(
            "You declared {name} unmanaged, so lemonfiber left it as the backup held it and \
             hands it nothing{nothing}"
        ));
    }
    if one.fields.rebuilt.is_empty() {
        return None;
    }
    let left = rebuilt(grounds, one).find(|(own, at)| confined.removed(at, own).is_err());
    Some(left.map_or_else(
        || {
            format!(
                "{name} lets nobody in until the next start hands it what it enforces: \
                 lemonfiber up"
            )
        },
        |(_, at)| {
            format!(
                "{} could not be taken away, so {name} enforces what it did when the backup was \
                 taken until the next start hands it what it enforces now: lemonfiber up",
                at.display()
            )
        },
    ))
}

#[cfg(test)]
mod tests;
