//! What every service is doing, and what the stack amounts to.

use super::super::Ctx;
use crate::docker::{
    condition, condition_of_the_stack, survey_beside, undeclared_beside, Condition, Service, State,
};
use crate::doctor::way_in::{Shut, WayIn, AT_A_GLANCE};
use crate::error::{Diagnose, Problem};
use crate::model::StatusReport;
use crate::stack::closure::resolve;
use crate::stack::standing::{brought, left_out};

/// What every service in the named forms is doing.
///
/// Naming no form reports the whole stack, because "what is running" is a
/// question about the machine rather than about a form — and an operator asking
/// it has usually forgotten which form they started.
pub(crate) async fn status(ctx: &Ctx, forms: &[String]) -> Result<StatusReport, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    let supported = ctx.settings.supported();
    let whole: Vec<String> = manifest.profile_ids();
    let profiles: Vec<String> = if forms.is_empty() {
        whole.clone()
    } else {
        resolve(&manifest, forms, supported)
            .map_err(|err| Box::new(err.problem()))?
            .profiles
            .into_iter()
            .collect()
    };

    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|err| Box::new(err.problem()))?;
    // Surveyed whole and narrowed after, because which forms are up is a question
    // about every service they hold rather than about the ones asked after.
    let halted = super::halted::load(ctx);
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let waiting = crate::settings::run::waiting(ctx, &manifest, &installed);
    let beside = crate::app::plugins::beside_waiting(ctx, &manifest, &installed, &waiting);
    let mut everything = survey_beside(&manifest, &beside, &whole, &containers, &halted, supported);
    shut_out(ctx, &manifest, &mut everything).await;
    let brought = brought(&manifest, supported, &beside, &everything);
    let active_forms: Vec<String> = brought.iter().map(|(form, _)| form.clone()).collect();
    let filtered = left_out(&manifest, &brought);
    let marked = crate::plugin::marks(&installed);
    // A service an active form's closure left out, and that is not there, is reported
    // among what was filtered. Listing it again as absent would say it failed to start.
    let services: Vec<_> = everything
        .into_iter()
        .filter(|service| profiles.contains(&service.profile))
        .filter(|service| !beside.replaced.contains(&service.id))
        .filter(|service| {
            service.state != State::Absent
                || !(filtered.iter().any(|out| out.id == service.id)
                    || waiting.iter().any(|held| held.service == service.id))
        })
        .collect();
    let running: std::collections::BTreeSet<String> = services
        .iter()
        .filter(|service| !matches!(service.state, State::Absent | State::Stopped))
        .map(|service| service.id.clone())
        .collect();
    let unowned = crate::seed::run::owning::unowned(
        ctx,
        (&manifest, &installed),
        Some(&running),
        crate::seed::run::owning::Asking::Every,
    )
    .await;
    let scheduled = crate::app::scheduled::standing(ctx, &installed, &containers).await;
    let condition = with_runs(
        if forms.is_empty() {
            condition_of_the_stack(&services, &active_forms)
        } else {
            condition(&services)
        },
        &scheduled,
    );

    Ok(StatusReport {
        forms: forms.to_vec(),
        active_forms,
        filtered,
        waiting,
        unowned,
        marked,
        nonconforming: crate::app::plugins::nonconforming(ctx),
        condition,
        undeclared: undeclared_beside(&manifest, &beside.services, &containers, &halted)
            .into_iter()
            .filter(|stranger| !scheduled.iter().any(|one| one.id == stranger.id))
            .collect(),
        services,
        scheduled,
        disturbs: crate::model::Disturbances::all(ctx.patience),
    })
}

/// The household's way in to the media server, each service on it standing as `surveyed` says.
pub(crate) fn way_in(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    surveyed: &[Service],
) -> Option<WayIn> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let installed = crate::app::plugins::read_or_empty(ctx);
    let open = crate::door::open_library(&manifest.services, installed.installed(), &fillers);
    WayIn::of(&fillers, open.is_some(), surveyed)
}

/// What the household asks for the media server at read as unhealthy among `surveyed` where
/// they are known not to get in: the guard in front of it, or the media server
/// itself. One that has not answered at a glance stands as the engine says.
async fn shut_out(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest, surveyed: &mut [Service]) {
    let mut shut = None;
    if let Some(way) = way_in(ctx, manifest, surveyed) {
        let found = way.shut(ctx.seams.http.as_ref(), AT_A_GLANCE).await;
        shut = found
            .filter(Shut::is_definite)
            .map(|_| way.asked_at().to_owned());
    }
    for asked in surveyed
        .iter_mut()
        .filter(|one| shut.as_ref() == Some(&one.id))
    {
        asked.state = State::Unhealthy;
    }
}

/// The forms the services up now are there for, or none where it cannot be asked.
pub(crate) async fn active(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Vec<String> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    let supported = ctx.settings.supported();
    let beside = crate::app::plugins::read_beside(ctx, manifest);
    let surveyed = survey_beside(
        manifest,
        &beside,
        &manifest.profile_ids::<Vec<String>>(),
        &containers,
        &super::halted::load(ctx),
        supported,
    );
    brought(manifest, supported, &beside, &surveyed)
        .into_iter()
        .map(|(form, _)| form)
        .collect()
}

/// `read`, degraded where it reads running and a run-and-exit service's last run failed.
fn with_runs(read: Condition, scheduled: &[crate::model::ScheduledService]) -> Condition {
    match read {
        Condition::Active | Condition::Partial if scheduled.iter().any(|one| !one.healthy()) => {
            Condition::Degraded
        }
        read => read,
    }
}

#[cfg(test)]
mod tests;
