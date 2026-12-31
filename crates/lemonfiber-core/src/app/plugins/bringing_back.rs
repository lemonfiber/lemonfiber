//! The stack's own services an install was moving in place of, started again when that
//! install is put back.
//!
//! A part moved in place takes its service's Compose name, so starting the plugin
//! recreates that container from the plugin's definition, and taking the plugin back off
//! the machine removes it. Putting the files back restores the stack's own definition and
//! starts nothing, so a running stack would be left without the service. A part whose
//! stack service had never run here had nothing in its place, so nothing is started for
//! it, and the next start offers its install again.

use futures_util::future::BoxFuture;

use crate::plugin::{Installed, Placed};
use crate::ports::docker::Lifecycle;

use super::super::putting_back::Left;
use super::super::Ctx;
use super::moving_in::Ran;

/// Start each stack service `would` was moving in place of that has run on this machine
/// once the install's own changes have gone back, where the rest of the stack is running,
/// as every start is made; what could not be started again, and each part that start
/// left running since who holds it could not be checked, said. A service `was`, the version
/// put back in the place of `would`, has of its own is left to it.
pub(super) fn brought_back<'a>(
    ctx: &'a Ctx,
    would: &'a Installed,
    was: Option<&'a Installed>,
) -> BoxFuture<'a, Vec<Left>> {
    Box::pin(async move {
        let ran = Ran::here(ctx).await;
        let returning: &[Placed] = was.map_or(&[], |was| was.services.as_slice());
        let replaced: Vec<String> = would
            .services
            .iter()
            .filter_map(|placed| placed.replaces.clone())
            .filter(|service| returning.iter().all(|placed| placed.service != *service))
            .filter(|service| ran.has_run(service))
            .collect();
        if replaced.is_empty() || !stack_running(ctx, &would.services, returning).await {
            return Vec::new();
        }
        said_left(
            &replaced,
            super::super::engine::started_alone(ctx, &replaced).await,
        )
    })
}

/// Each of `replaced`, where `started` says it was not started again, with why, and each part
/// it says was left running since who holds it could not be checked.
fn said_left(
    replaced: &[String],
    started: Result<(bool, Vec<crate::model::Unchecked>), Box<crate::error::Problem>>,
) -> Vec<Left> {
    let (because, unchecked) = match started {
        Ok((true, unchecked)) => (None, unchecked),
        Ok((false, unchecked)) => (Some(NOT_STARTED.to_owned()), unchecked),
        Err(problem) => (Some(problem.summary), Vec::new()),
    };
    let unstarted = because.into_iter().flat_map(|because| {
        replaced.iter().map(move |service| Left {
            target: service.clone(),
            because: because.clone(),
        })
    });
    unstarted
        .chain(unchecked.into_iter().map(|one| Left {
            because: format!(
                "who holds it could not be checked through {}, so it was left running, as \
                 lemonfiber's record says it holds it: {}",
                one.adapter,
                one.why.why()
            ),
            target: one.service,
        }))
        .collect()
}

/// What a stack service Compose would not start again is left as.
const NOT_STARTED: &str = "the stack's own service could not be started again after the \
                           install was put back, so it is not running until the stack is \
                           started";

/// Whether any of the stack's services other than those `off` and `on` is running.
async fn stack_running(ctx: &Ctx, off: &[Placed], on: &[Placed]) -> bool {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .is_ok_and(|containers| {
            containers.iter().any(|container| {
                container.lifecycle == Lifecycle::Running
                    && !off
                        .iter()
                        .chain(on)
                        .any(|placed| placed.service == container.service)
            })
        })
}

#[cfg(test)]
mod tests;
