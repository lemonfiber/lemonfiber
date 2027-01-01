//! Which of the services a stack declares are in the stack here: each a form last started
//! holds, and each with a container here that lemonfiber did not stop. What watches the
//! stack and what measures it both take their services from this.

use std::collections::BTreeSet;

use lemonfiber_bundled::PINNED;

use super::Ctx;
use super::plugins::moving_in::{Ran, uninstalled};
use crate::error::Problem;
use crate::plugin::Installed;
use crate::seed::run::Watched;
use crate::stack::standing::brings;

/// What is in the stack here, by each service's id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Here {
    /// Each service a form last started holds, or that has a container lemonfiber did not
    /// stop.
    services: BTreeSet<String>,
    /// Each service every container of which lemonfiber stopped itself.
    stopped: BTreeSet<String>,
    /// Why the engine could not say which containers there are, where it could not.
    pub(crate) unread: Option<String>,
}

impl Here {
    /// Whether `service` is in the stack here.
    pub(crate) fn holds(&self, service: &str) -> bool {
        self.services.contains(service)
    }

    /// Whether lemonfiber stopped `service` itself, and nothing started it since.
    pub(crate) fn stopped(&self, service: &str) -> bool {
        self.stopped.contains(service)
    }

    /// `watched` less every service that is not in the stack here, who answers at which
    /// address among them all left whole.
    pub(crate) fn narrowing(&self, mut watched: Watched) -> Watched {
        watched.services.retain(|service| self.holds(&service.id));
        for one in &mut watched.installed {
            one.services.retain(|placed| self.holds(&placed.service));
        }
        watched
    }
}

/// What of `watched` is in the stack here. Where the engine cannot say which containers there
/// are, what the forms last started hold, and why it could not.
///
/// # Errors
///
/// Where the stack cannot be read.
pub(crate) async fn here(ctx: &Ctx, watched: &Watched) -> Result<Here, Box<Problem>> {
    let returning = crate::autostart::run::load(ctx);
    let register = super::plugins::read_or_empty(ctx);
    let started = returning.last_started();
    standing(ctx, watched, (started, &[]), register.installed()).await
}

/// What of `watched` an act that leaves `installed` as everything installed leaves in the
/// stack here.
///
/// # Errors
///
/// Where the stack cannot be read.
pub(crate) async fn leaving(
    ctx: &Ctx,
    watched: &Watched,
    installed: &[Installed],
) -> Result<Here, Box<Problem>> {
    let returning = crate::autostart::run::load(ctx);
    standing(ctx, watched, (returning.last_started(), &[]), installed).await
}

/// What of `watched` a start of `forms` leaves in the stack here, once it stopped each
/// service of `stopping`.
///
/// # Errors
///
/// Where the stack cannot be read, or the forms cannot be resolved.
pub(crate) async fn coming(
    ctx: &Ctx,
    watched: &Watched,
    (forms, stopping): (&[String], &[String]),
) -> Result<Here, Box<Problem>> {
    let register = super::plugins::read_or_empty(ctx);
    standing(ctx, watched, (Some(forms), stopping), register.installed()).await
}

/// What of `watched` is in the stack where `forms` were last started, each service of
/// `stopping` is stopped and `every` plugin is installed.
async fn standing(
    ctx: &Ctx,
    watched: &Watched,
    (forms, stopping): (Option<&[String]>, &[String]),
    every: &[Installed],
) -> Result<Here, Box<Problem>> {
    let mut services = held(ctx, forms, (&watched.installed, every)).await?;
    let mut stopped = BTreeSet::new();
    let unread = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(containers) => {
            let halted = super::engine::halted::load(ctx);
            let (held, left): (Vec<_>, Vec<_>) = containers
                .into_iter()
                .filter(|container| !container.one_off)
                .partition(|container| {
                    halted.holds(container) || stopping.contains(&container.service)
                });
            let left: BTreeSet<String> = left
                .into_iter()
                .map(|container| container.service)
                .collect();
            stopped.extend(
                held.into_iter()
                    .map(|container| container.service)
                    .filter(|service| !left.contains(service)),
            );
            services.extend(left);
            None
        }
        Err(failure) => Some(failure.to_string()),
    };
    Ok(Here {
        services,
        stopped,
        unread,
    })
}

/// Each service `forms`, the ones last started, hold, among the stack's own and those of
/// `installed`, with `every` plugin installed:
/// what starting them now would bring up here, one that waits for the operator and one that
/// runs at the times its schedule names among it, less each part never installed or run
/// here. None where none was ever started.
async fn held(
    ctx: &Ctx,
    forms: Option<&[String]>,
    (installed, every): (&[Installed], &[Installed]),
) -> Result<BTreeSet<String>, Box<Problem>> {
    let Some(forms) = forms else {
        return Ok(BTreeSet::new());
    };
    let (manifest, plan) = super::engine::resolved(ctx, forms)?;
    let waiting = crate::settings::run::waiting(ctx, &manifest, every);
    let beside = super::plugins::beside_waiting(ctx, &manifest, every, &waiting);
    let ran = Ran::here(ctx).await;
    let offered: BTreeSet<&str> = uninstalled(PINNED, installed)
        .into_iter()
        .map(|one| one.first_party.plugin)
        .filter(|plugin| !ran.has_run(plugin))
        .collect();
    let timed = crate::scheduled::of(ctx, installed)
        .into_iter()
        .filter(|one| plan.profiles.contains(&one.profile))
        .filter(|one| !beside.replaced.contains(&one.service))
        .map(|one| one.service);
    let brought: BTreeSet<String> = brings(&manifest, &beside, &plan)
        .into_iter()
        .chain(timed)
        .filter(|service| !offered.contains(service.as_str()))
        .collect();
    let left_out: Vec<String> = installed
        .iter()
        .flat_map(|one| &one.services)
        .filter(|placed| {
            placed.fronts.as_ref().is_some_and(|fronted| {
                !brought.contains(fronted)
                    && manifest
                        .services
                        .iter()
                        .any(|service| &service.id == fronted)
            })
        })
        .map(|placed| placed.service.clone())
        .collect();
    Ok(brought
        .into_iter()
        .filter(|service| !left_out.contains(service))
        .collect())
}

#[cfg(test)]
mod tests;
