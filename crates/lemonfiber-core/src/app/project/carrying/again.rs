//! What ran before an act stopped it to copy its files, started again where that act is refused.

use crate::app::Ctx;
use crate::app::project::{aimed, created_anew};
use crate::ports::docker::Lifecycle;
use crate::stack::compose::Action;

/// What is said where the engine did not say which services ran before one may have been stopped.
const UNKNOWN_TO_RUN: &str = "Docker did not say which services ran before this, so one of them \
     may be off now: lemonfiber up starts what is off";

/// Each of `services` whose container runs, or nothing where the engine does not say.
pub(crate) async fn living(ctx: &Ctx, services: &[String]) -> Option<Vec<String>> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await.ok()?;
    let running = listed
        .into_iter()
        .filter(|one| !one.one_off && one.lifecycle == Lifecycle::Running)
        .map(|one| one.service)
        .filter(|service| services.contains(service));
    Some(running.collect())
}

/// Start the containers of `services` again, as they are, saying where they do not. Where which
/// ran is not known, that is said.
pub(crate) async fn started_again(ctx: &Ctx, services: Option<Vec<String>>) {
    let Some(services) = services else {
        ctx.narrator.say(UNKNOWN_TO_RUN).await;
        return;
    };
    if services.is_empty() {
        return;
    }
    let command = aimed(ctx, &services, &Action::Restart(services.clone()));
    let readied = created_anew(ctx, &services).await;
    let ran = readied.is_ok() && {
        let ran = ctx.seams.runner.run(&command).await;
        ran.is_ok_and(|output| output.succeeded())
    };
    if !ran {
        ctx.narrator
            .say(&format!(
                "{} did not start again: lemonfiber up starts what is off",
                services.join(", ")
            ))
            .await;
    }
}
