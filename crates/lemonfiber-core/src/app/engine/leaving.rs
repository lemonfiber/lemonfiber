//! Taking the whole stack down where a service keeps files only its container points to.

use crate::app::Ctx;
use crate::stack::compose::Action;

/// `command`, which carries `action` out, less what it may not do since the files of a service
/// could not be carried over.
pub(super) async fn settled(ctx: &Ctx, action: &Action, command: &[String]) -> Vec<String> {
    match action {
        Action::Down => down(ctx, command).await,
        _ => ctx.carrying.without(command),
    }
}

/// `command`, which takes every container of the project away, once the files services kept in
/// volumes nobody named are carried over. Where those of a service could not be, that service
/// is stopped and keeps its container, and the command answered takes every other away and
/// leaves the networks, which the one that stays is on.
async fn down(ctx: &Ctx, command: &[String]) -> Vec<String> {
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default();
    let mut services: Vec<String> = containers
        .into_iter()
        .filter(|one| !one.one_off)
        .map(|one| one.service)
        .collect();
    services.sort();
    services.dedup();
    let mounts = |service: &str| crate::app::project::mounted(ctx, service);
    let over = crate::app::project::carried_over(ctx, (&services, &[]), &mounts).await;
    let (staying, going): (Vec<String>, Vec<String>) = services
        .into_iter()
        .partition(|service| over.refuses(service));
    ctx.carrying.noted(over);
    if staying.is_empty() {
        return command.to_vec();
    }
    let stop = crate::app::project::aimed(ctx, &staying, &Action::Stop(staying.clone()));
    if going.is_empty() {
        return stop;
    }
    let _ = ctx.seams.runner.run(&stop).await;
    crate::app::project::aimed(ctx, &going, &Action::Remove(going.clone()))
}

#[cfg(test)]
mod tests;
