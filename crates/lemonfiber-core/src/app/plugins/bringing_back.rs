//! The stack's own services an install was moving in place of, started again when that
//! install is put back.
//!
//! A part moved in place takes its service's Compose name, so starting the plugin
//! recreates that container from the plugin's definition, and taking the plugin back off
//! the machine removes it. Putting the files back restores the stack's own definition and
//! starts nothing, so a running stack would be left without the service. A part whose
//! stack service did not run as the install began had nothing in its place, whatever a
//! plugin of that id left in its directory, so nothing is started for it.

use crate::plugin::Installed;
use crate::ports::docker::Lifecycle;
use crate::settings::before::Stood;

use super::super::putting_back::Left;
use super::super::Ctx;
use super::moving_in::Ran;

/// Start each stack service `would` was moving in place of that ran as its install began,
/// which `stood` says, once the install's own changes have gone back, where the rest of the
/// stack is running, as every start is made; what could not be started again, and each part
/// that start left running since who holds it could not be checked, said. Where nothing says
/// what stood, as at an update, each that has run on this machine. None is started that an
/// install which was cut off holds back.
pub(super) async fn brought_back(
    ctx: &Ctx,
    would: &Installed,
    stood: Option<&[Stood]>,
) -> Vec<Left> {
    let here = Ran::here(ctx).await;
    let held = super::cut_off::unfinished(ctx);
    let ran = |service: &str| match stood {
        Some(stood) => stood.iter().any(|one| one.ran && one.service == service),
        None => here.has_run(service),
    };
    let replaced: Vec<String> = would
        .services
        .iter()
        .filter_map(|placed| placed.replaces.clone())
        .filter(|service| ran(service) && !held.contains(service))
        .collect();
    if replaced.is_empty() || !stack_running(ctx, would).await {
        return Vec::new();
    }
    said_left(
        &replaced,
        super::super::engine::started_alone(ctx, &replaced).await,
    )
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
                one.adapter, one.why
            ),
            target: one.service,
        }))
        .collect()
}

/// What a stack service Compose would not start again is left as.
const NOT_STARTED: &str = "the stack's own service could not be started again after the \
                           install was put back, so it is not running until the stack is \
                           started";

/// Whether any of the stack's services other than `would`'s is running.
async fn stack_running(ctx: &Ctx, would: &Installed) -> bool {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .is_ok_and(|containers| {
            containers.iter().any(|container| {
                container.lifecycle == Lifecycle::Running
                    && !would
                        .services
                        .iter()
                        .any(|placed| placed.service == container.service)
            })
        })
}

#[cfg(test)]
mod tests;
