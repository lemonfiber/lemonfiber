//! The stopped containers tied to a network the engine holds no longer. The engine starts a
//! container on the network it was created on, by its name, and on each other one by its id,
//! and refuses where one of them went, so each such container is taken away, its volumes
//! kept, and created again before anything starts it.

use std::collections::BTreeSet;

use lemonfiber_ports::docker::{Container, Network};

use super::super::handing::{aimed, obeyed};
use super::{fetched, read, running, with_insiders};
use crate::app::Ctx;
use crate::error::Problem;
use crate::project::document::named;
use crate::stack::compose::Action;

/// Whether `container` is stopped and the engine starts it on a network of the project that is
/// not among `held`, or it is on one that is not, or that is held as another of the same
/// name. Not where `held` is nothing, the engine not having said what it holds.
pub(super) async fn severed(ctx: &Ctx, container: &Container, held: Option<&[Network]>) -> bool {
    let Some(held) = held.filter(|_| !running(container)) else {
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
/// goes with `going`, and each stopped one running inside the network of one of them.
pub(crate) async fn loose(ctx: &Ctx, services: &[String], going: &[String]) -> Vec<String> {
    let project = &ctx.settings.project;
    let Ok(mut held) = ctx.seams.networks.networks(project).await else {
        return Vec::new();
    };
    held.retain(|network| !going.contains(&network.name));
    let mut stopped = ctx.seams.engine.list(project).await.unwrap_or_default();
    stopped.retain(|container| !running(container));
    let mut loose = BTreeSet::new();
    for container in &stopped {
        if services.contains(&container.service) && severed(ctx, container, Some(&held)).await {
            loose.insert(container.service.clone());
        }
    }
    if loose.is_empty() {
        return Vec::new();
    }
    with_insiders(&read(ctx), &stopped, loose)
        .into_iter()
        .collect()
}

/// Take away the container of each of `services` [`loose`] names, once the image each is
/// created again on is here; each taken away.
///
/// # Errors
///
/// Where an image could not be fetched, or a container could not be taken away.
pub(crate) async fn let_go(ctx: &Ctx, services: &[String]) -> Result<Vec<String>, Box<Problem>> {
    let loose = loose(ctx, services, &[]).await;
    if !loose.is_empty() {
        fetched(ctx, &loose, &[]).await?;
        let removing = aimed(ctx, &loose, &Action::Remove(loose.clone()));
        obeyed(ctx, &loose, &removing).await?;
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
