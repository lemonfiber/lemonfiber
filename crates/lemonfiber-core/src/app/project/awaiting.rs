//! The services inside another's network whose own program is not started yet, since that
//! network is not closed: told from the last line each wrote, which is then the waiting
//! program's own. To the engine each only runs, or keeps restarting.

use std::collections::{BTreeMap, BTreeSet};

use super::super::Ctx;
use super::converging::placed_inside;
use crate::docker::{Service, State};
use crate::fence::NOT_STARTED;

/// `services` with each whose own program is not started yet said to wait for its guard, which
/// is among what it needs.
pub(crate) async fn marked(ctx: &Ctx, mut services: Vec<Service>) -> Vec<Service> {
    let asked: Vec<String> = services
        .iter()
        .filter(|service| {
            matches!(
                service.state,
                State::Starting
                    | State::Running
                    | State::CrashLooping
                    | State::Unhealthy
                    | State::Failed
            )
        })
        .map(|service| service.id.clone())
        .collect();
    let waiting = waiting(ctx, &asked).await;
    if waiting.is_empty() {
        return services;
    }
    let guards: BTreeMap<String, String> = inside(ctx).into_iter().collect();
    for service in &mut services {
        if waiting.contains(&service.id) {
            service.state = State::AwaitingGuard;
            if let Some(guard) = guards.get(&service.id) {
                if !service.depends_on.contains(guard) {
                    service.depends_on.push(guard.clone());
                }
            }
        }
    }
    services
}

/// Each of `asked` running inside another's network whose last line says its own program is
/// not started, reading nothing where none of them does.
pub(crate) async fn waiting(ctx: &Ctx, asked: &[String]) -> BTreeSet<String> {
    let inside: Vec<String> = inside(ctx)
        .into_iter()
        .map(|(service, _)| service)
        .filter(|service| asked.contains(service))
        .collect();
    if inside.is_empty() {
        return BTreeSet::new();
    }
    let mut last = BTreeMap::new();
    for line in crate::app::engine::lately(ctx, &inside).await {
        last.insert(line.service, line.line);
    }
    last.into_iter()
        .filter(|(_, line)| line.starts_with(NOT_STARTED))
        .map(|(service, _)| service)
        .collect()
}

/// Each service written inside another's network, with the one holding it.
pub(crate) fn inside(ctx: &Ctx) -> Vec<(String, String)> {
    placed_inside(ctx)
        .into_iter()
        .map(|one| (one.service, one.root))
        .collect()
}

#[cfg(test)]
mod tests;
