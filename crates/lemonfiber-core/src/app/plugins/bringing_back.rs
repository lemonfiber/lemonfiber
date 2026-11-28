//! The stack's own services an install was moving in place of, started again when that
//! install is put back.
//!
//! A part moved in place takes its service's Compose name, so starting the plugin
//! recreates that container from the plugin's definition, and taking the plugin back off
//! the machine removes it. Putting the files back restores the stack's own definition and
//! starts nothing, so a running stack would be left without the service. A part whose
//! stack service had never run here had nothing in its place, so nothing is started for
//! it, and the next start offers its install again.

use crate::plugin::Installed;
use crate::ports::docker::Lifecycle;

use super::super::putting_back::Left;
use super::super::Ctx;
use super::moving_in::Ran;

/// Start each stack service `would` was moving in place of that has run on this machine
/// once the install's own changes have gone back, where the rest of the stack is running,
/// as every start is made; what could not be started again, said.
pub(super) async fn brought_back(ctx: &Ctx, would: &Installed) -> Vec<Left> {
    let ran = Ran::here(ctx).await;
    let replaced: Vec<String> = would
        .services
        .iter()
        .filter_map(|placed| placed.replaces.clone())
        .filter(|service| ran.has_run(service))
        .collect();
    if replaced.is_empty() || !stack_running(ctx, would).await {
        return Vec::new();
    }
    let because = match super::super::engine::started_alone(ctx, &replaced).await {
        Ok(true) => return Vec::new(),
        Ok(false) => NOT_STARTED.to_owned(),
        Err(problem) => problem.summary,
    };
    replaced
        .into_iter()
        .map(|service| Left {
            target: service,
            because: because.clone(),
        })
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
