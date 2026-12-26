//! A fence created again outside a start's reach: its rules pass only the networks it was
//! handed when it was created, so it joins another only by being created again, and every
//! service running inside it with it.

use std::collections::BTreeSet;

use super::super::Ctx;
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};

/// The commands taking away the containers of `services`, a fence and what runs inside it,
/// and starting them again from the project as written; none where there is no project
/// directory.
pub(super) fn commands(ctx: &Ctx, services: &[String]) -> Vec<Vec<String>> {
    let Some(stack) = super::directory(ctx) else {
        return Vec::new();
    };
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
