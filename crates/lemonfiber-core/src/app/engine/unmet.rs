//! The refusal of a restart that reaches a service waiting for one with no container yet: a
//! companion the project gives it that only a start creates.

use crate::app::Ctx;
use crate::error::Problem;
use crate::error::codes::life::RESTART_UNMET;
use crate::project::Project;
use crate::stack::closure::Plan;
use crate::stack::compose::Action;

/// Refuse `action` where it is a restart `plan` resolves that reaches a service of `project`
/// waiting for one the engine holds no container of; let it be where the engine will not say
/// what it holds.
///
/// # Errors
///
/// The refusal, naming each such service and what it waits for.
pub(super) async fn refused(
    ctx: &Ctx,
    action: &Action,
    project: &Project,
    plan: &Plan,
) -> Result<(), Box<Problem>> {
    let Action::Restart(named) = action else {
        return Ok(());
    };
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let unmet = listed
        .map(|containers| {
            let held = containers.into_iter().map(|one| one.service).collect();
            let documents: Vec<String> = std::iter::once(project.text.clone())
                .chain(crate::app::project::overlays(ctx))
                .collect();
            crate::project::unmet(&documents, &plan.profiles, named, &held)
        })
        .unwrap_or_default();
    if unmet.is_empty() {
        return Ok(());
    }
    let waiting: Vec<String> = unmet
        .iter()
        .map(|(service, missing)| format!("{service} waits for {}", missing.join(" and ")))
        .collect();
    Err(Box::new(Problem::declared(
        RESTART_UNMET,
        format!(
            "Nothing was restarted, because no container was created yet for what a service \
             waits for: {}",
            waiting.join(", ")
        ),
    )))
}
