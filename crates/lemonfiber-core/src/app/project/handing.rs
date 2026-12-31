//! A fence created again outside a start's reach: its rules pass only the networks it was
//! handed when it was created, so it joins another only by being created again, and every
//! service running inside it with it.

use std::collections::BTreeSet;

use super::super::Ctx;
use crate::app::engine::grounded;
use crate::app::engine::launching::Launch;
use crate::error::codes::stack::CONTAINER_NOT_RENEWED;
use crate::error::{Problem, Remedy};
use crate::ports::process::{Failure, Output};
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};

/// Take away the containers of `services`, a fence and what runs inside it, and start them
/// again from the project as written.
///
/// # Errors
///
/// Where one of them mounts the data location and that is not there, before any is taken away,
/// and where they could not be taken away, or not be started again.
pub(super) async fn recreated(ctx: &Ctx, services: &[String]) -> Result<(), Box<Problem>> {
    grounded::over(ctx, services).await?;
    let [removing, starting] = [
        Action::Remove(services.to_vec()),
        Action::Start(services.to_vec()),
    ]
    .map(|action| aimed(ctx, services, &action));
    obeyed(ctx, services, &removing).await?;
    let launched = Launch::of(ctx, services).run(&starting).await?;
    renewed(services, launched.whole()?)
}

/// The command `action` is, aimed at `services` of the project as written.
pub(super) fn aimed(ctx: &Ctx, services: &[String], action: &Action) -> Vec<String> {
    let stack = super::directory(ctx).unwrap_or_default();
    let profiles: BTreeSet<String> = services
        .iter()
        .flat_map(|service| super::activating(ctx, service))
        .collect();
    let plan = Plan {
        profiles: profiles.into_iter().collect(),
        services: services.to_vec(),
        ..Plan::one("", "")
    };
    build(&plan, &ctx.settings, &stack, action, ctx.environment)
}

/// Run `command`, which takes away the containers of `services` or creates them again and
/// starts none.
///
/// # Errors
///
/// Where it did not succeed, naming those services and why.
pub(super) async fn obeyed(
    ctx: &Ctx,
    services: &[String],
    command: &[String],
) -> Result<(), Box<Problem>> {
    renewed(services, ctx.seams.runner.run(command).await)
}

/// Whether what `ran` for the containers of `services` succeeded.
///
/// # Errors
///
/// Where it did not, naming those services and why.
fn renewed(services: &[String], ran: Result<Output, Failure>) -> Result<(), Box<Problem>> {
    let why = match ran {
        Ok(output) if output.succeeded() => return Ok(()),
        Ok(refused) => refused.stderr.trim().to_owned(),
        Err(why) => why.to_string(),
    };
    Err(Box::new(
        Problem::new(
            CONTAINER_NOT_RENEWED,
            format!(
                "The containers of {} could not be taken away and created again, so nothing \
                 was started",
                services.join(", ")
            ),
            "lemonfiber creates these containers again from the project as written, and one \
             started now would run as it was created, outside its fence or on an image the \
             project no longer names.",
            Remedy::new("Check the container engine is running, then start again"),
        )
        .with_detail(why),
    ))
}
