//! Taking the whole stack down where a service keeps files only its container points to.

use crate::app::Ctx;
use crate::model::CarriedOver;
use crate::stack::compose::Action;

/// What is said where a stack is stopped and not taken away, the engine not saying what there is.
const ONLY_STOPPED: &str = "Docker did not say which containers there are, and one of them may be \
     all that leads to somebody's files. So nothing is taken away: the services are only stopped. \
     Run lemonfiber down again once Docker answers.";

/// `command`, which carries `action` out, less what it may not do since the files of a service
/// could not be carried over.
pub(super) async fn settled(ctx: &Ctx, action: &Action, command: &[String]) -> Vec<String> {
    match action {
        Action::Down => down(ctx, command).await,
        _ => crate::app::project::without(ctx, command),
    }
}

/// `command`, which takes every container of the project away, once the files services kept in
/// volumes nobody named are carried over. Where those of a service could not be, or its version
/// mounts nothing where they lie, that service is stopped and keeps its container, and the command answered takes every other away and
/// leaves the networks, which the one that stays is on. Where the engine does not say which
/// containers there are, the command answered only stops them, and that is noted.
async fn down(ctx: &Ctx, command: &[String]) -> Vec<String> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        ctx.carrying.noted(CarriedOver {
            unasked: true,
            ..CarriedOver::default()
        });
        ctx.narrator.say(ONLY_STOPPED).await;
        let words = command.iter().take_while(|word| *word != "down").cloned();
        return words.chain(std::iter::once("stop".to_owned())).collect();
    };
    let mut services: Vec<String> = containers
        .iter()
        .filter(|one| !one.one_off)
        .map(|one| one.service.clone())
        .collect();
    services.sort();
    services.dedup();
    let mounts = |service: &str| crate::app::project::mounted(ctx, service);
    let mut over = crate::app::project::carried_over(ctx, (&services, &[]), &mounts).await;
    let placed = |service: &str| {
        let theirs = crate::app::project::operators(ctx, service);
        [crate::app::project::mounted(ctx, service), theirs].concat()
    };
    let unplaced = crate::app::project::unplaced(ctx, &services, &containers, &placed).await;
    let fresh = unplaced
        .into_iter()
        .filter(|one| !over.refuses(&one.service));
    let fresh: Vec<_> = fresh.collect();
    over.uncarried.extend(fresh);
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
