//! A fence created again outside a start's reach: its rules pass only the networks it was
//! handed when it was created, so it joins another only by being created again, and every
//! service running inside it with it.

use std::collections::BTreeSet;

use super::super::engine::registry::{ran, Unrun};
use super::super::Ctx;
use crate::error::Problem;
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};

/// Why a command did not do what it was run for.
#[derive(Debug)]
pub(super) enum Unobeyed {
    /// A registry still kept back an image for its rate limit after the last run.
    Throttled(Box<Problem>),
    /// What the program said, or why it could not be run.
    Said(String),
}

impl std::fmt::Display for Unobeyed {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        into.write_str(match self {
            Self::Throttled(problem) => &problem.summary,
            Self::Said(said) => said,
        })
    }
}

/// Run `command`, again after a wait where a registry keeps back an image it fetches.
///
/// # Errors
///
/// Why it did not succeed.
pub(super) async fn obeyed(ctx: &Ctx, command: &[String]) -> Result<(), Unobeyed> {
    match ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(command)).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(Unobeyed::Said(refused.stderr.trim().to_owned())),
        Err(Unrun::Throttled(problem)) => Err(Unobeyed::Throttled(problem)),
        Err(why) => Err(Unobeyed::Said(why.to_string())),
    }
}

/// The commands taking away the containers of `services`, a fence and what runs inside it,
/// and starting them again from the project as written.
pub(super) fn commands(ctx: &Ctx, services: &[String]) -> Vec<Vec<String>> {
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
    [
        Action::Remove(services.to_vec()),
        Action::Start(services.to_vec()),
    ]
    .iter()
    .map(|action| build(&plan, &ctx.settings, &stack, action, ctx.environment))
    .collect()
}
