//! What a watch stopped, written down where that can still be.

use std::future::Future;

use tokio::runtime::Handle;

use crate::config::paths::JOURNAL;
use crate::journal::{Change, Kind};
use crate::stack::compose::Action;

use super::super::Ctx;
use super::asking::PATIENCE;

/// What the history calls what a watch did.
pub(super) const WATCH: &str = "watch";

/// Write down that `by` stopped `services`: as stops lemonfiber made itself, and in the
/// journal.
///
/// Best effort, and waited for only so long: the drive that was lost may hold the records too.
/// Nothing is written where the settings file they lie beside is not there.
pub(super) async fn recorded(ctx: &Ctx, by: &'static str, services: &[String]) {
    let (halted, named) = (ctx.clone(), services.to_vec());
    in_time(ctx, async move {
        let action = Action::Stop(named.clone());
        super::super::engine::halted::after(&halted, &action, &named).await;
    })
    .await;
    noted(ctx, by, services, |service| Kind::Ran {
        service: service.to_owned(),
        running: false,
    })
    .await;
}

/// Write down that the guard stops what runs over a data location that is gone, before it does,
/// so nothing by itself starts it again at this restart of the machine.
pub(super) async fn guarded(ctx: &Ctx) {
    let stopping = ctx.clone();
    in_time(ctx, async move {
        crate::app::boot::guard_stops(&stopping).await;
    })
    .await;
}

/// Write down that the guard ended by itself, so the next start somebody asks for starts the one
/// this machine keeps running again.
pub(super) async fn ended(ctx: &Ctx) {
    let ending = ctx.clone();
    in_time(ctx, async move {
        crate::app::boot::guard_ended(&ending).await;
    })
    .await;
}

/// Write down in the journal what `by` did to `services`, each as `kind` has it, as
/// [`recorded`] does.
pub(super) async fn noted(
    ctx: &Ctx,
    by: &'static str,
    services: &[String],
    kind: impl Fn(&str) -> Kind,
) {
    let changes: Vec<Change> = services
        .iter()
        .map(|service| Change {
            at: ctx.stamp(),
            operation: by.to_owned(),
            target: service.clone(),
            kind: kind(service),
        })
        .collect();
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    in_time(ctx, async move {
        let _ = crate::app::recover::journalled(&env.with_file_name(JOURNAL), &changes);
    })
    .await;
}

/// Do `writing` beside the settings file, for only so long, and not at all where that file is
/// not there.
async fn in_time(ctx: &Ctx, writing: impl Future<Output = ()> + Send + 'static) {
    let env = ctx.settings.env_file.clone();
    let at = Handle::current();
    let writing = tokio::task::spawn_blocking(move || {
        if env.is_some_and(|env| env.is_file()) {
            at.block_on(writing);
        }
    });
    let _ = tokio::time::timeout(PATIENCE, writing).await;
}
