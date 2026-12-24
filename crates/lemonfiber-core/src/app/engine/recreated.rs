//! The services a start or a restart brought up, each waited on until it answers.
//!
//! A container the program running the project created again is running before the
//! service in it answers, and the service it fronts or the one asking it may be asked
//! straight after the start. So the containers are read before the start runs and again
//! once its services settle, and every service whose container is another one is asked
//! through the adapter in front of it until it says it answers.

use std::collections::{BTreeMap, BTreeSet};

use super::super::Ctx;
use crate::model::Unran;
use crate::ports::docker::{Container, Health, Lifecycle};
use crate::ports::service::Failure;
use crate::wiring::Filler;

/// The engine's id for the container of each service of the project, and what it was
/// doing, as it stood before a start ran.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Containers(BTreeMap<String, (String, Lifecycle)>);

impl Containers {
    /// Each service's container as the engine holds it now, and what it is doing: none where
    /// it cannot say.
    pub(crate) async fn read(ctx: &Ctx) -> Self {
        Self::listed(ctx).await.unwrap_or_default()
    }

    /// Each service's container as the engine holds it now, and what it is doing.
    ///
    /// # Errors
    ///
    /// Why not, where the engine cannot be asked what it holds.
    pub(crate) async fn listed(ctx: &Ctx) -> Result<Self, String> {
        let listed = ctx
            .seams
            .engine
            .list(&ctx.settings.project)
            .await
            .map_err(|failure| {
                format!("the container engine could not be asked what runs: {failure}")
            })?;
        Ok(Self(
            listed
                .into_iter()
                .map(|container| (container.service, (container.id, container.lifecycle)))
                .collect(),
        ))
    }

    /// Whether `service`'s container was running when these were read.
    pub(crate) fn ran(&self, service: &str) -> bool {
        matches!(self.0.get(service), Some((_, Lifecycle::Running)))
    }

    /// Whether `service`'s container was one the engine may still bring up or answer from:
    /// running, paused, or restarting.
    pub(crate) fn live(&self, service: &str) -> bool {
        matches!(
            self.0.get(service),
            Some((
                _,
                Lifecycle::Running | Lifecycle::Paused | Lifecycle::Restarting
            ))
        )
    }

    /// The engine's id for the container of each of `services` it may still bring up.
    pub(crate) fn live_ids(&self, services: &[String]) -> Vec<String> {
        services
            .iter()
            .filter(|service| self.live(service))
            .filter_map(|service| self.0.get(service).map(|(id, _)| id.clone()))
            .collect()
    }

    /// Each service whose container `now` holds is another than the one held here.
    fn recreated(&self, now: &Self) -> BTreeSet<String> {
        now.0
            .iter()
            .filter(|(service, (id, _))| {
                self.0.get(*service).is_some_and(|(before, _)| before != id)
            })
            .map(|(service, _)| service.clone())
            .collect()
    }
}

/// Wait, within a restart's patience each, for every service whose container is another
/// than `before` held to answer, asked through the adapter in front of it or the one it is;
/// a service asked over no contract is not waited on.
pub(crate) async fn answered(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
) {
    let _ = came_up(ctx, manifest, before, &[]).await;
}

/// Each of `started`, and each service whose container is another than `before` held,
/// but those that run on a schedule and exit, waited on within a restart's patience until the engine reads it healthy, or running
/// where it declares no probe, and then until the adapter in front of it, or the one it
/// is, says its upstream answers; each that did not, with why.
pub(crate) async fn came_up(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
    started: &[String],
) -> Vec<Unran> {
    came_up_within(ctx, manifest, before, started, crate::patience::RESTART).await
}

/// [`came_up`], each waited on within `patience` rather than a restart's.
pub(crate) async fn came_up_within(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
    started: &[String],
    patience: crate::patience::Patience,
) -> Vec<Unran> {
    let mut brought = before.recreated(&Containers::read(ctx).await);
    brought.extend(started.iter().cloned());
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    for scheduled in crate::scheduled::all(Some(manifest), &installed) {
        brought.remove(&scheduled.service);
    }
    if brought.is_empty() {
        return Vec::new();
    }
    let mut unran = Vec::new();
    for service in &brought {
        let settled = |read: &Option<Container>| healthy(read.as_ref());
        if !settled(&container(ctx, service).await) {
            let read = patience.until(|| container(ctx, service), settled).await;
            if !settled(&read) {
                unran.push(Unran {
                    service: service.clone(),
                    because: format!(
                        "it did not become healthy within {} seconds{}",
                        patience.longest().as_secs(),
                        super::settling::standing(ctx, service).await
                    ),
                });
            }
        }
    }
    let unhealthy: BTreeSet<String> = unran.iter().map(|one| one.service.clone()).collect();
    let project = super::super::project::directory(ctx);
    let fillers = super::super::targets::host_fillers(ctx, manifest, project.as_deref());
    let speakers: BTreeSet<&str> = fillers
        .services()
        .filter(|filler| brought.contains(&filler.id) && !unhealthy.contains(&filler.id))
        .map(|filler| fillers.fronting(filler).unwrap_or(filler).id.as_str())
        .filter(|speaker| !unhealthy.contains(*speaker))
        .collect();
    for speaker in fillers
        .services()
        .filter(|filler| speakers.contains(filler.id.as_str()) && filler.contract.is_some())
    {
        if let Some(because) = unanswered(ctx, speaker, patience).await {
            unran.push(Unran {
                service: speaker.id.clone(),
                because,
            });
        }
    }
    unran
}

/// Why `speaker` did not say its upstream answers within `patience`, or nothing
/// where it did.
async fn unanswered(
    ctx: &Ctx,
    speaker: &Filler,
    patience: crate::patience::Patience,
) -> Option<String> {
    let adapter = match crate::plugin::reaching::filling(ctx, speaker).await {
        Ok(adapter) => adapter,
        Err(why) => return Some(format!("it could not be asked whether it answers: {why}")),
    };
    let ready = |answer: &Result<bool, Failure>| matches!(answer, Ok(true));
    if ready(&adapter.ready().await) {
        return None;
    }
    let answer = patience.until(|| adapter.ready(), ready).await;
    (!ready(&answer)).then(|| {
        format!(
            "it did not say its upstream answers within {} seconds",
            patience.longest().as_secs()
        )
    })
}

/// `service`'s container as the engine reads it now, where it holds one.
async fn container(ctx: &Ctx, service: &str) -> Option<Container> {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .ok()?
        .into_iter()
        .find(|container| container.service == service)
}

/// Whether `container` is running and healthy, or running and declaring no probe.
fn healthy(container: Option<&Container>) -> bool {
    container.is_some_and(|container| {
        container.lifecycle == Lifecycle::Running
            && matches!(container.health, Health::Healthy | Health::None)
    })
}

#[cfg(test)]
mod tests;
