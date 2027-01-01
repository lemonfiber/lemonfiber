//! What an act would take from the outside watcher, said before anybody agrees to it.

use super::{SURPLUS, gone, said_of, taken_back, unlisted, watched_under, withheld};
use crate::app::Ctx;
use crate::app::here::{Here, coming, leaving};
use crate::app::watcher::covering::wanted;
use crate::app::watcher::kept;
use crate::plugin::Register;
use crate::seed::State;
use crate::seed::run::Watched;
use crate::wiring::Fillers;

/// What a start of `forms` that stops each service of `stopping` would take from the outside
/// watcher, as its rehearsal and its question say it: nothing where it would take nothing or
/// nothing fills `status.watch`. A watcher that does not answer is judged by the record of
/// the monitors it was given.
pub(crate) async fn unwatching(ctx: &Ctx, forms: &[String], stopping: &[String]) -> Option<String> {
    let (stack, fillers) = crate::seed::run::watched(ctx)?;
    crate::app::watcher::filled_by(&fillers)?;
    let here = coming(ctx, &stack, (forms, stopping)).await.ok()?;
    taken(ctx, (stack, &fillers), &here, None).await
}

/// What an act that leaves `register` as the record of what is installed would take from the
/// outside watcher, as its rehearsal and its question say it, or why it would keep back what
/// it would take: nothing as [`unwatching`] says nothing.
pub(crate) async fn losing(ctx: &Ctx, register: &Register) -> Option<String> {
    let (stack, fillers) = crate::seed::run::watched_over(ctx, register)?;
    crate::app::watcher::filled_by(&fillers)?;
    let here = leaving(ctx, &stack, register.installed()).await.ok()?;
    taken(ctx, (stack, &fillers), &here, withheld(ctx)).await
}

/// What of the monitors of `stack` is taken away with `here` left in it, or why none is:
/// `kept_back`, or an engine that listed no containers.
async fn taken(
    ctx: &Ctx,
    (stack, fillers): (Watched, &Fillers),
    here: &Here,
    kept_back: Option<String>,
) -> Option<String> {
    let stack = here.narrowing(stack);
    let should = wanted(ctx, &stack.services, &stack.installed, &stack.addressed).await;
    let held = kept::held(ctx);
    let monitors = match crate::app::watcher::asked(ctx, fillers).await {
        Some(watcher) => watcher.monitors().await.ok(),
        None => None,
    };
    let going: Vec<String> = gone(&held, monitors.as_deref().unwrap_or_default(), &should)
        .into_iter()
        .filter(|tag| {
            monitors
                .as_deref()
                .is_none_or(|monitors| watched_under(&held, monitors, tag))
        })
        .collect();
    if going.is_empty() {
        return None;
    }
    if let Some(why) = here.unread.as_deref().map(unlisted).or(kept_back) {
        return Some(format!("{SURPLUS}: {why}"));
    }
    said_of(&taken_back(&going, &State::WouldTakeBack).collect::<Vec<_>>())
}
