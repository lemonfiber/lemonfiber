//! The services that run outside the fence the project places them behind: each whose
//! container is not in the network of its fence's container, or whose fence has none
//! running, as the engine says where each runs.

use lemonfiber_manifest::Manifest;

use super::converging::running;
use crate::app::Ctx;
use crate::ports::docker::Container;

/// Each of `fenced` with a container in `containers` running anywhere but in the network of
/// its fence's own running container.
pub(crate) fn outside(containers: &[Container], fenced: &[String]) -> Vec<String> {
    let up = |service: &str| {
        containers
            .iter()
            .find(|container| container.service == service && running(container))
    };
    fenced
        .iter()
        .filter(|service| {
            up(service).is_some_and(|container| {
                up(&crate::fence::of(service))
                    .is_none_or(|fence| container.inside.as_ref() != Some(&fence.id))
            })
        })
        .cloned()
        .collect()
}

/// Each service this machine's project places behind a fence that runs outside it now: none
/// where the engine or the record of what is installed cannot be read.
pub(crate) async fn left_outside(ctx: &Ctx, manifest: &Manifest) -> Vec<String> {
    let Ok(register) = crate::app::plugins::read(ctx) else {
        return Vec::new();
    };
    let fenced = super::guarded(ctx, manifest, register.installed()).fenced;
    if fenced.is_empty() {
        return Vec::new();
    }
    let containers = ctx.seams.engine.list(&ctx.settings.project).await;
    outside(&containers.unwrap_or_default(), &fenced)
}

#[cfg(test)]
mod tests;
