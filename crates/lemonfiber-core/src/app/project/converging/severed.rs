//! The stopped containers tied to a network the engine holds no longer. The engine starts a
//! container on the network it was created on, by its name, and on each other one by its id,
//! and refuses where one of them went, so each such container is taken away, its volumes
//! kept, and created again before anything starts it.

use std::collections::BTreeSet;

use lemonfiber_ports::docker::{Container, Failure, Lifecycle, Network};

use super::super::handing::{aimed, obeyed};
use super::{fetched, placed_inside, read, with_insiders};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::CreatedAgain;
use crate::project::document::named;
use crate::stack::compose::Action;

/// Whether `container` holds no process: one paused is not stopped.
fn stopped(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Created | Lifecycle::Exited | Lifecycle::Dead
    )
}

/// Whether `container` is stopped and the engine starts it on a network of the project that is
/// not among `held`, or it is on one that is not, or that is held as another of the same
/// name. Not where `held` is nothing, the engine not having said what it holds.
///
/// # Errors
///
/// Where the engine would not say which networks the container is on.
pub(super) async fn severed(
    ctx: &Ctx,
    container: &Container,
    held: Option<&[Network]>,
) -> Result<bool, Failure> {
    let Some(held) = held.filter(|_| stopped(container)) else {
        return Ok(false);
    };
    let ours = named(&ctx.settings.project, "");
    let footing = ctx.seams.networks.footing(&container.id).await?;
    let holding = |name: &str| held.iter().find(|network| network.name == name);
    let gone = footing.starts_on.starts_with(&ours) && holding(&footing.starts_on).is_none();
    Ok(gone
        || footing
            .endpoints
            .iter()
            .filter(|endpoint| endpoint.network.starts_with(&ours))
            .any(|endpoint| {
                holding(&endpoint.network)
                    .is_none_or(|network| !endpoint.id.is_empty() && endpoint.id != network.id)
            }))
}

/// The containers created again before a start, and why that cannot be said of every one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Loosened {
    /// Each one created again.
    pub(crate) created: Vec<CreatedAgain>,
    /// Which ones it cannot be said of, and why, in words.
    pub(crate) unread: Option<String>,
}

impl Loosened {
    /// These, said before an act, with each one `later` names that they do not.
    pub(crate) fn beside(mut self, later: Self) -> Self {
        for one in later.created {
            if !self.created.iter().any(|said| said.service == one.service) {
                self.created.push(one);
            }
        }
        self.unread = later.unread.or(self.unread);
        self
    }

    /// Nothing said, the engine having answered `why` when asked what it holds.
    fn unlisted(why: &Failure) -> Self {
        Self {
            created: Vec::new(),
            unread: Some(format!(
                "Whether a stopped container is created again before it starts cannot be said, \
                 because the container engine did not say what it holds: {why}."
            )),
        }
    }
}

/// Each of `services` whose container is stopped and tied to a network that is gone, or that
/// goes with `going`, and each one inside the network of one of them: of those one may still
/// run, without a network since the one it is inside stopped.
pub(crate) async fn loose(ctx: &Ctx, services: &[String], going: &[String]) -> Vec<CreatedAgain> {
    loosened(ctx, services, going).await.created
}

/// What [`loose`] answers, and why it cannot be said of every one of `services`.
pub(crate) async fn loosened(ctx: &Ctx, services: &[String], going: &[String]) -> Loosened {
    if services.is_empty() {
        return Loosened::default();
    }
    let project = &ctx.settings.project;
    let mut held = match ctx.seams.networks.networks(project).await {
        Ok(held) => held,
        Err(why) => return Loosened::unlisted(&why),
    };
    held.retain(|network| !going.contains(&network.name));
    let containers = match ctx.seams.engine.list(project).await {
        Ok(containers) => containers,
        Err(why) => return Loosened::unlisted(&why),
    };
    let mut loose = BTreeSet::new();
    let mut unread = BTreeSet::new();
    for container in containers
        .iter()
        .filter(|one| services.contains(&one.service))
    {
        match severed(ctx, container, Some(&held)).await {
            Ok(false) => {}
            Ok(true) => {
                loose.insert(container.service.clone());
            }
            Err(_) => {
                unread.insert(container.service.clone());
            }
        }
    }
    let created = if loose.is_empty() {
        Vec::new()
    } else {
        with_insiders(&read(ctx), &containers, loose)
            .into_iter()
            .map(|service| CreatedAgain {
                running: up(&containers, &service),
                service,
            })
            .collect()
    };
    let unread = (!unread.is_empty()).then(|| {
        let services: Vec<String> = unread.into_iter().collect();
        format!(
            "Whether these are created again before they start cannot be said, because the \
             container engine did not say which networks they are on: {}.",
            services.join(", ")
        )
    });
    Loosened { created, unread }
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
/// image each is created again on is here; each taken away.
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
