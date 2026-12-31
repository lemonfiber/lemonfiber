//! The services a start or a restart brought up, each waited on until it answers.
//!
//! A container the program running the project created again is running before the
//! service in it answers, and the service it fronts or the one asking it may be asked
//! straight after the start. So the containers are read before the start runs and again
//! once its services settle, and every service whose container is another one is asked
//! through the adapter in front of it until it says it answers.

use std::collections::{BTreeMap, BTreeSet};

use super::super::project::Loosened;
use super::super::Ctx;
use crate::model::Unran;
use crate::ports::docker::{Container, Health, Lifecycle};
use crate::ports::service::Failure;
use crate::seed::run::Followed;
use crate::wiring::Filler;

/// The engine's id for every container of each service of the project, and what each was
/// doing, as it stood before a start ran; whether the engine could not say; each service the
/// command running the start installed before it; what the steps after those installs came to;
/// and each stopped container said to be created again before it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Containers(
    BTreeMap<String, Vec<(String, Lifecycle)>>,
    bool,
    BTreeSet<String>,
    Followed,
    Loosened,
);

impl Containers {
    /// Each service's container as the engine holds it now, and what it is doing: none, and
    /// said unread, where it cannot say.
    pub(crate) async fn read(ctx: &Ctx) -> Self {
        Self::listed(ctx)
            .await
            .unwrap_or_else(|_| Self::holding(BTreeMap::new(), true))
    }

    /// These containers alone, `unread` where the engine could not say what it held.
    fn holding(held: BTreeMap<String, Vec<(String, Lifecycle)>>, unread: bool) -> Self {
        Self(
            held,
            unread,
            BTreeSet::new(),
            Followed::default(),
            Loosened::default(),
        )
    }

    /// Whether the engine could not say what it held when these were read.
    pub(crate) const fn unread(&self) -> bool {
        self.1
    }

    /// These containers, `installed` named as installed by the command running the start.
    pub(crate) fn installing(mut self, installed: &[String]) -> Self {
        self.2.extend(installed.iter().cloned());
        self
    }

    /// These containers, `followed` named as what the steps after the installs before the start
    /// came to.
    pub(crate) fn leaving(mut self, followed: Followed) -> Self {
        self.3 = followed;
        self
    }

    /// What the steps after what the command running the start installed came to.
    pub(crate) const fn followed(&self) -> &Followed {
        &self.3
    }

    /// These containers, `again` named as created again before the start.
    pub(crate) fn creating_again(mut self, again: Loosened) -> Self {
        self.4 = again;
        self
    }

    /// Each stopped container said to be created again before the start.
    pub(crate) const fn created_again(&self) -> &Loosened {
        &self.4
    }

    /// Whether the command running the start installed `service` before it.
    pub(crate) fn installed(&self, service: &str) -> bool {
        self.2.contains(service)
    }

    /// Each service's container as the engine holds it now, and what it is doing. A container
    /// that runs one command of its service once is none of them: no stop of the service stops
    /// it, and no start brings it back.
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
        let mut held: BTreeMap<String, Vec<(String, Lifecycle)>> = BTreeMap::new();
        for container in listed.into_iter().filter(|one| !one.one_off) {
            held.entry(container.service)
                .or_default()
                .push((container.id, container.lifecycle));
        }
        Ok(Self::holding(held, false))
    }

    /// Whether a container of `service` was running when these were read.
    pub(crate) fn ran(&self, service: &str) -> bool {
        self.of(service)
            .any(|(_, lifecycle)| matches!(lifecycle, Lifecycle::Running))
    }

    /// Whether a container of `service` was one the engine may still bring up or answer
    /// from: running, paused, or restarting.
    pub(crate) fn live(&self, service: &str) -> bool {
        self.of(service).any(|(_, lifecycle)| alive(*lifecycle))
    }

    /// Each service with a container the engine may still bring up or answer from.
    pub(crate) fn living(&self) -> BTreeSet<String> {
        self.0
            .keys()
            .filter(|service| self.live(service))
            .cloned()
            .collect()
    }

    /// The engine's id for every container of each of `services` it may still bring up.
    pub(crate) fn live_ids(&self, services: &[String]) -> Vec<String> {
        services
            .iter()
            .flat_map(|service| self.of(service))
            .filter(|(_, lifecycle)| alive(*lifecycle))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Every container of `service`, with what it was doing.
    fn of(&self, service: &str) -> impl Iterator<Item = &(String, Lifecycle)> {
        self.0.get(service).into_iter().flatten()
    }

    /// Each service whose container `now` holds is another than the one held here.
    fn recreated(&self, now: &Self) -> BTreeSet<String> {
        now.0
            .iter()
            .filter(|(service, containers)| {
                self.0.get(*service).is_some_and(|before| {
                    containers
                        .iter()
                        .any(|(id, _)| !before.iter().any(|(was, _)| was == id))
                })
            })
            .map(|(service, _)| service.clone())
            .collect()
    }
}

/// Whether a container doing `lifecycle` is one the engine may still bring up or answer
/// from.
const fn alive(lifecycle: Lifecycle) -> bool {
    matches!(
        lifecycle,
        Lifecycle::Running | Lifecycle::Paused | Lifecycle::Restarting
    )
}

/// Wait, within a restart's patience each, for every service whose container is another
/// than `before` held to answer, asked through the adapter in front of it or the one it is;
/// a service asked over no contract, or one of `halted`, is not waited on.
pub(crate) async fn answered(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
    halted: &BTreeSet<String>,
) {
    let patience = crate::patience::RESTART;
    let _ = came_up_within(ctx, manifest, before, &[], patience, halted).await;
}

/// Each of `started`, and each service whose container is another than `before` held,
/// but those that run on a schedule and exit and those of `halted`, waited on within
/// `patience` until the engine reads it healthy, or running where it declares no probe,
/// and then until the adapter in front of it, or the one it is, says its upstream
/// answers; each that did not, with why.
pub(crate) async fn came_up_within(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
    started: &[String],
    patience: crate::patience::Patience,
    halted: &BTreeSet<String>,
) -> Vec<Unran> {
    let mut brought = before.recreated(&Containers::read(ctx).await);
    brought.extend(started.iter().cloned());
    brought.retain(|service| !halted.contains(service));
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
    let fillers = every_filler(ctx, manifest);
    let live = Containers::listed(ctx).await.ok();
    let running = |speaker: &str| {
        brought.contains(speaker) || live.as_ref().is_none_or(|now| now.live(speaker))
    };
    let speakers: BTreeSet<&str> = fillers
        .services()
        .filter(|filler| brought.contains(&filler.id) && !unhealthy.contains(&filler.id))
        .map(|filler| fillers.fronting(filler).unwrap_or(filler).id.as_str())
        .filter(|speaker| !unhealthy.contains(*speaker) && running(speaker))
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

/// Who fills each ask among every service of the stack and of what is installed, those
/// held back and those owed a proof kept, so an adapter owed a proof is found in front of
/// its part; among those a seed acts on, where what is installed cannot be read so.
pub(crate) fn every_filler(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> crate::wiring::Fillers {
    crate::seed::run::read_watched(ctx).map_or_else(
        |_| {
            let project = super::super::project::directory(ctx);
            super::super::targets::host_fillers(ctx, manifest, project.as_deref())
        },
        |(watched, _)| watched.addressed,
    )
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
