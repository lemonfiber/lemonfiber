//! The services a start or a restart brought up, each waited on until it answers.
//!
//! A container the program running the project created again is running before the
//! service in it answers, and the service it fronts or the one asking it may be asked
//! straight after the start. So the containers are read before the start runs and again
//! once its services settle, and every service whose container is another one is asked
//! through the adapter in front of it until it says it answers.

use std::collections::{BTreeMap, BTreeSet};

use futures_util::future::join_all;

use super::super::Ctx;
use super::launching::Footing;
use crate::model::Unran;
use crate::patience::Patience;
use crate::ports::docker::{Container, Health, Lifecycle};
use crate::ports::service::Failure;
use crate::seed::run::Followed;
use crate::wiring::Filler;

/// The engine's id for every container of each service of the project, and what each was
/// doing, as it stood before a start ran; whether the engine could not say; each service the
/// command running the start installed before it; and what the steps after those installs
/// came to; and what the start stands on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Containers(
    BTreeMap<String, Vec<(String, Lifecycle)>>,
    bool,
    BTreeSet<String>,
    Followed,
    Footing,
);

impl Containers {
    /// Each service's container as the engine holds it now, and what it is doing: none, and
    /// said unread, where it cannot say.
    pub(crate) async fn read(ctx: &Ctx) -> Self {
        Self::listed(ctx).await.unwrap_or_else(|_| {
            Self(
                BTreeMap::new(),
                true,
                BTreeSet::new(),
                Followed::default(),
                Footing::default(),
            )
        })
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

    /// These containers, with what the start of them stands on.
    pub(crate) fn standing_on(mut self, footing: Footing) -> Self {
        self.4 = footing;
        self
    }

    /// What the start of them stands on.
    pub(crate) const fn footing(&self) -> &Footing {
        &self.4
    }

    /// What the steps after what the command running the start installed came to.
    pub(crate) const fn followed(&self) -> &Followed {
        &self.3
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
        Ok(Self(
            held,
            false,
            BTreeSet::new(),
            Followed::default(),
            Footing::default(),
        ))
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

/// Wait for every service whose container is another than `before` held to answer, asked
/// through the adapter in front of it or the one it is, as [`came_up_within`] does.
pub(crate) async fn answered(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
    halted: &BTreeSet<String>,
) {
    let _ = came_up_within(ctx, manifest, before, &[], halted).await;
}

/// Each of `started`, and each service whose container is another than `before` held, but those
/// that run on a schedule and exit and those of `halted`, waited on side by side within the
/// bound `ctx` is held to: until the engine reads it healthy, or running where it declares no
/// probe, and then until the adapter in front of it, or the one it is, says its upstream
/// answers; each that did not, with why.
pub(crate) async fn came_up_within(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Containers,
    started: &[String],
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
    let fillers = every_filler(ctx, manifest);
    let mut behind: BTreeMap<&str, (Option<&Filler>, Vec<&str>)> = BTreeMap::new();
    for service in &brought {
        let filler = fillers.services().find(|one| one.id == *service);
        let speaker = filler.map(|one| fillers.fronting(one).unwrap_or(one));
        let at = speaker.map_or(service.as_str(), |one| one.id.as_str());
        let (_, services) = behind.entry(at).or_insert((speaker, Vec::new()));
        services.push(service.as_str());
    }
    let waits = behind
        .into_values()
        .map(|(speaker, services)| came_up(ctx, speaker, services));
    let (unhealthy, silent): (Vec<_>, Vec<_>) = join_all(waits).await.into_iter().unzip();
    let mut unran: Vec<Unran> = unhealthy.into_iter().flatten().collect();
    unran.sort_by(|one, other| one.service.cmp(&other.service));
    unran.extend(silent.into_iter().flatten());
    unran
}

/// Each of `services`, which `speaker` speaks for, that is not healthy in time, with why, and
/// why `speaker` does not say its upstream answers, where it does not. One that runs and whose
/// upstream did not come up is not asked, and said so.
async fn came_up(
    ctx: &Ctx,
    speaker: Option<&Filler>,
    services: Vec<&str>,
) -> (Vec<Unran>, Option<Unran>) {
    let listing = || async { ctx.seams.engine.list(&ctx.settings.project).await.ok() };
    let settled = |held: &Option<Vec<Container>>| unhealthy(&services, held.as_deref()).is_empty();
    let patience = Patience::within(ctx.left());
    let held = (ctx.until(patience, None, listing, settled).await).flatten();
    let down = unhealthy(&services, held.as_deref());
    let mut unran = Vec::new();
    for service in &down {
        unran.push(Unran {
            service: (*service).to_owned(),
            because: format!(
                "it did not become healthy within {} seconds{}",
                ctx.whole().as_secs(),
                super::settling::standing(ctx, service).await
            ),
        });
    }
    let runs = |speaker: &str| {
        services.contains(&speaker)
            || (held.as_ref()).is_none_or(|held| {
                held.iter()
                    .any(|one| one.service == speaker && !one.one_off && alive(one.lifecycle))
            })
    };
    let speaker = speaker
        .filter(|one| one.contract.is_some() && down.len() < services.len())
        .filter(|one| !down.contains(&one.id.as_str()) && runs(&one.id));
    let Some(speaker) = speaker else {
        return (unran, None);
    };
    let because = if down.is_empty() {
        unanswered(ctx, speaker).await
    } else {
        Some(format!(
            "it was not asked whether its upstream answers, since {} did not come up",
            down.join(", ")
        ))
    };
    let silent = because.map(|because| Unran {
        service: speaker.id.clone(),
        because,
    });
    (unran, silent)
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

/// Each of `services` that is not healthy among `held`, every one of them where the engine did
/// not say what it holds.
fn unhealthy<'s>(services: &[&'s str], held: Option<&[Container]>) -> Vec<&'s str> {
    let of = |service: &str| held?.iter().find(|one| one.service == service);
    let services = services.iter().copied();
    services.filter(|service| !healthy(of(service))).collect()
}

/// Why `speaker` did not say its upstream answers in time, or nothing where it did.
async fn unanswered(ctx: &Ctx, speaker: &Filler) -> Option<String> {
    let adapter = match crate::plugin::reaching::filling(ctx, speaker).await {
        Ok(adapter) => adapter,
        Err(why) => return Some(format!("it could not be asked whether it answers: {why}")),
    };
    let ready = |answer: &Result<bool, Failure>| matches!(answer, Ok(true));
    let patience = Patience::within(ctx.left());
    let answer = ctx.until(patience, None, || adapter.ready(), ready).await;
    (!answer.is_some_and(|answer| ready(&answer))).then(|| {
        format!(
            "it did not say its upstream answers within {} seconds",
            ctx.whole().as_secs()
        )
    })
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
