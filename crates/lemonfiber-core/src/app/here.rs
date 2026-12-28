//! Which of the services a stack declares are in the stack here: each a form last started
//! holds, and each with a container here that lemonfiber did not stop. What watches the
//! stack and what measures it both take their services from this.

use std::collections::BTreeSet;

use lemonfiber_bundled::PINNED;
use lemonfiber_manifest::Manifest;

use super::plugins::moving_in::{uninstalled, Ran};
use super::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::seed::run::Watched;

/// What is in the stack here, by each service's id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Here {
    /// Each service a form last started holds, or that has a container lemonfiber did not
    /// stop.
    services: BTreeSet<String>,
    /// Why the engine could not say which containers there are, where it could not.
    pub(crate) unread: Option<String>,
}

impl Here {
    /// Whether `service` is in the stack here.
    pub(crate) fn holds(&self, service: &str) -> bool {
        self.services.contains(service)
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
    let mut services = held(ctx, &watched.installed).await?;
    let unread = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(containers) => {
            let halted = super::engine::halted::load(ctx);
            services.extend(
                containers
                    .into_iter()
                    .filter(|container| !container.one_off && !halted.holds(container))
                    .map(|container| container.service),
            );
            None
        }
        Err(failure) => Some(failure.to_string()),
    };
    Ok(Here { services, unread })
}

/// Each service the forms last started hold, among the stack's own and those of `installed`:
/// none where none was ever started.
async fn held(ctx: &Ctx, installed: &[Installed]) -> Result<BTreeSet<String>, Box<Problem>> {
    let returning = crate::autostart::run::load(ctx);
    let Some(forms) = returning.last_started() else {
        return Ok(BTreeSet::new());
    };
    let (manifest, plan) = super::engine::resolved(ctx, forms)?;
    let ran = Ran::here(ctx).await;
    let offered: BTreeSet<&str> = uninstalled(PINNED, installed)
        .into_iter()
        .map(|one| one.first_party.plugin)
        .filter(|plugin| !ran.has_run(plugin))
        .collect();
    let planned: BTreeSet<String> = plan
        .services
        .into_iter()
        .filter(|service| !offered.contains(service.as_str()))
        .collect();
    Ok(beside(&manifest, installed, &plan.profiles, planned))
}

/// `planned`, and each service of `installed` in one of `profiles` that the stack does not
/// declare itself and that fronts none the stack declares and the plan leaves out.
fn beside(
    manifest: &Manifest,
    installed: &[Installed],
    profiles: &BTreeSet<String>,
    planned: BTreeSet<String>,
) -> BTreeSet<String> {
    let left_out: BTreeSet<&str> = manifest
        .services
        .iter()
        .map(|service| service.id.as_str())
        .filter(|service| !planned.contains(*service))
        .collect();
    let brought: Vec<String> = installed
        .iter()
        .filter(|one| profiles.contains(&crate::plugin::profile_of(one)))
        .flat_map(|one| &one.services)
        .filter(|placed| !left_out.contains(placed.service.as_str()))
        .filter(|placed| {
            placed
                .fronts
                .as_deref()
                .is_none_or(|fronted| !left_out.contains(fronted))
        })
        .map(|placed| placed.service.clone())
        .collect();
    planned.into_iter().chain(brought).collect()
}

#[cfg(test)]
mod tests;
