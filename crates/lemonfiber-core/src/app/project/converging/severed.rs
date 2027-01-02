//! The stopped containers tied to a network the engine holds no longer. The engine starts a
//! container on the network it was created on, by its name, and on each other one by its id,
//! and refuses where one of them went, so each such container is taken away, its volumes
//! kept, and created again before anything starts it.

use std::collections::BTreeSet;

use lemonfiber_ports::docker::{Container, Lifecycle, Network};

use super::super::handing::{aimed, obeyed};
use super::{fetched, movable, placed_inside, read, taken_away, with_insiders};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::CreatedAgain;
use crate::project::document::named;
use crate::stack::compose::Action;

/// Whether `container` holds no process: one paused is not stopped.
pub(in crate::app::project) fn stopped(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Created | Lifecycle::Exited | Lifecycle::Dead
    )
}

/// Whether `container` is stopped and was created inside the network of a container that is not
/// among `held`, on which the engine starts it no more.
pub(super) fn unhoused(container: &Container, held: &[Container]) -> bool {
    let host = container.inside.as_ref();
    stopped(container) && host.is_some_and(|host| !held.iter().any(|one| one.id == *host))
}

/// Whether `container` is stopped and the engine starts it on a network of the project that is
/// not among `held`, or it is on one that is not, or that is held as another of the same
/// name. Not where `held` is nothing, the engine not having said what it holds.
pub(super) async fn severed(ctx: &Ctx, container: &Container, held: Option<&[Network]>) -> bool {
    let Some(held) = held.filter(|_| stopped(container)) else {
        return false;
    };
    let ours = named(&ctx.settings.project, "");
    let footing = ctx
        .seams
        .networks
        .footing(&container.id)
        .await
        .unwrap_or_default();
    let holding = |name: &str| held.iter().find(|network| network.name == name);
    let gone = footing.starts_on.starts_with(&ours) && holding(&footing.starts_on).is_none();
    gone || footing
        .endpoints
        .iter()
        .filter(|endpoint| endpoint.network.starts_with(&ours))
        .any(|endpoint| {
            holding(&endpoint.network)
                .is_none_or(|network| !endpoint.id.is_empty() && endpoint.id != network.id)
        })
}

/// Each of `services` whose container is stopped and tied to a network that is gone, or that
/// goes with `going`, and each one inside the network of one of them: of those one may still
/// run, without a network since the one it is inside stopped.
pub(crate) async fn loose(ctx: &Ctx, services: &[String], going: &[String]) -> Vec<CreatedAgain> {
    let project = &ctx.settings.project;
    let Ok(mut held) = ctx.seams.networks.networks(project).await else {
        return Vec::new();
    };
    held.retain(|network| !going.contains(&network.name));
    let containers = ctx.seams.engine.list(project).await.unwrap_or_default();
    let mut loose = BTreeSet::new();
    for container in &containers {
        if services.contains(&container.service) && severed(ctx, container, Some(&held)).await {
            loose.insert(container.service.clone());
        }
    }
    if loose.is_empty() {
        return Vec::new();
    }
    with_insiders(&read(ctx), &containers, loose)
        .into_iter()
        .map(|service| CreatedAgain {
            running: up(&containers, &service),
            service,
        })
        .collect()
}

/// Whether `service` has a container among `containers` that is not stopped.
fn up(containers: &[Container], service: &str) -> bool {
    containers
        .iter()
        .any(|container| container.service == service && !stopped(container))
}

/// What is said of `service`, which runs without the network it was in and is started again
/// for it, after `lost`, how it lost that. It is not asked what it is doing: it has no
/// network to be asked over, and that is no fault of its own.
pub(in crate::app::project) fn unasked(service: &str, lost: &str) -> String {
    format!(
        "{lost}, so {service} is started again. Without that network it could not be asked what \
         it is doing, so it cannot be told whether anything downloading there is interrupted"
    )
}

/// Say each of `going` that still runs inside the network of a service that does not, which
/// the engine took from it when that one stopped.
pub(super) async fn said(ctx: &Ctx, going: &[String]) {
    let placed = placed_inside(ctx);
    if !placed.iter().any(|one| going.contains(&one.service)) {
        return;
    }
    let project = &ctx.settings.project;
    let containers = ctx.seams.engine.list(project).await.unwrap_or_default();
    for one in placed.iter().filter(|one| {
        going.contains(&one.service) && up(&containers, &one.service) && !up(&containers, &one.root)
    }) {
        let lost = format!(
            "{} runs in the network of {}, which is gone",
            one.service, one.root
        );
        ctx.narrator.say(&unasked(&one.service, &lost)).await;
    }
}

/// Take away the container of each of `services` [`loose`] names that does not run, once the
/// image each is created again on is here and its files came along; each taken away.
///
/// # Errors
///
/// Where an image could not be fetched, or a container could not be taken away.
pub(crate) async fn let_go(ctx: &Ctx, services: &[String]) -> Result<Vec<String>, Box<Problem>> {
    let loose: Vec<String> = loose(ctx, services, &[])
        .await
        .into_iter()
        .filter(|one| !one.running)
        .map(|one| one.service)
        .collect();
    if !loose.is_empty() {
        fetched(ctx, &loose, &[]).await?;
    }
    let loose = movable(ctx, loose).await;
    if !loose.is_empty() {
        let removing = |gone: Vec<String>| aimed(ctx, &gone, &Action::Remove(gone.clone()));
        taken_away(ctx, &loose, removing).await?;
    }
    Ok(loose)
}

/// [`let_go`] of `services`, and create each again without starting it, for a restart, which
/// creates none.
///
/// # Errors
///
/// As [`let_go`], and where one could not be created again.
pub(crate) async fn created_anew(ctx: &Ctx, services: &[String]) -> Result<(), Box<Problem>> {
    let loose = let_go(ctx, services).await?;
    if loose.is_empty() {
        return Ok(());
    }
    let creating = aimed(ctx, &loose, &Action::Create(loose.clone()));
    obeyed(ctx, &loose, &creating).await
}
