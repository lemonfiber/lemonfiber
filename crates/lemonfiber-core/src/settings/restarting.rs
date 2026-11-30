use crate::app::Ctx;
use crate::ports::docker::Lifecycle;
use crate::stack::compose::Action;

pub(crate) async fn running(ctx: &Ctx, services: &[String]) -> Vec<String> {
    if services.is_empty() {
        return Vec::new();
    }
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    services
        .iter()
        .filter(|service| {
            containers.iter().any(|container| {
                container.service == **service && container.lifecycle == Lifecycle::Running
            })
        })
        .cloned()
        .collect()
}

pub(crate) async fn listed(ctx: &Ctx) -> Vec<String> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    containers
        .into_iter()
        .filter(|container| container.lifecycle == Lifecycle::Running)
        .map(|container| container.service)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// `services` brought up again on the project a change wrote, each one the engine created
/// again waited on until it answers; why they could not be, where they could not.
pub(crate) async fn restarted(ctx: &Ctx, services: &[String]) -> Option<String> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let scheduled = crate::scheduled::all(&installed);
    let (owed, kept): (Vec<String>, Vec<String>) = services
        .iter()
        .cloned()
        .partition(|service| scheduled.iter().any(|one| one.service == *service));
    crate::app::scheduled::owe(ctx, &installed, Some(&owed));
    if kept.is_empty() {
        return None;
    }
    let action = Action::Start(kept);
    let invocation = match crate::app::engine::invocation(ctx, &[], &action).await {
        Ok(invocation) => invocation,
        Err(problem) => return Some(problem.summary),
    };
    if let Err(refused) = crate::app::engine::before(ctx, &action, &invocation.addressed) {
        return Some(refused.summary);
    }
    if let Err(refused) = invocation.renewal.carried_out(ctx).await {
        return Some(refused.summary);
    }
    let before = crate::app::engine::Containers::read(ctx).await;
    let said = match crate::app::engine::throttled::ran(ctx.narrator.as_ref(), &|| {
        ctx.seams.runner.run(&invocation.command)
    })
    .await
    {
        Ok(output) if output.succeeded() => {
            if let Ok(manifest) = ctx.stack.manifest() {
                crate::app::engine::recreated::answered(ctx, &manifest, &before).await;
            }
            None
        }
        Ok(refused) => Some(format!(
            "the container engine would not recreate them: {}",
            refused.stderr.trim()
        )),
        Err(why) => Some(why.to_string()),
    };
    crate::app::engine::halted::after(ctx, &action, &invocation.addressed).await;
    said
}
