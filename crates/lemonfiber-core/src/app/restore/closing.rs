//! A stream guard a restore put back, left holding nothing to enforce: what the archive holds
//! is what it enforced when the backup was taken, which refuses no key made since. It lets
//! nobody in until the next start hands it what it enforces now.
//!
//! One the operator declared unmanaged keeps what the archive held, since nothing here would
//! hand it anything.

use lemonfiber_contract::capabilities::stream::guard;

use crate::app::Ctx;
use crate::backup::{Grounds, Scope};
use crate::plugin::Placed;
use crate::ports::filesystem::Lying;

/// Take away what each stream guard a restore of `scope` put back beneath `grounds` rebuilds
/// once it is handed what it enforces, saying aloud which guard lets nobody in until then.
/// Read off what is installed and declared unmanaged as the restore left it.
pub(super) async fn closed(ctx: &Ctx, grounds: &Grounds, scope: &Scope) {
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    let mut unmanaged = ctx.settings.unmanaged.clone();
    if let Some(file) = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|env| crate::config::store::read(env).ok())
    {
        unmanaged.extend(crate::config::unmanaged_from_env(&file));
    }
    let placed = register.installed().iter().flat_map(|one| &one.services);
    for one in placed.filter(|one| guards(one) && restored(scope, one)) {
        if let Some(said) = held(
            ctx,
            grounds,
            one,
            crate::unmanaged::covers(&unmanaged, &one.service),
        ) {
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
    let within = grounds.services();
    let there: Vec<_> = one
        .fields
        .rebuilt
        .iter()
        .filter(|path| lemonfiber_manifest::container::is_source(path))
        .map(|path| grounds.service(&one.service).join(path))
        .filter(|at| ctx.seams.confined.lies(at, &within) == Lying::Plain)
        .collect();
    let name = &one.service;
    if theirs {
        let nothing = if there.is_empty() && !one.fields.rebuilt.is_empty() {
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
    let left = there.iter().find(|at| std::fs::remove_file(at).is_err());
    Some(left.map_or_else(
        || {
            format!(
                "{name} lets nobody in until the next start hands it what it enforces: \
                 lemonfiber up"
            )
        },
        |at| {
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
