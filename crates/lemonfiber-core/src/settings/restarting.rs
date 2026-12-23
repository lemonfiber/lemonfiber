use crate::app::Ctx;
use crate::model::Unran;
use crate::ports::docker::Lifecycle;
use crate::stack::compose::Action;

pub(crate) async fn running(ctx: &Ctx, services: &[String]) -> Vec<String> {
    if services.is_empty() {
        return Vec::new();
    }
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    services
        .iter()
        .filter(|service| {
            containers.iter().any(|container| {
                container.service == **service && container.lifecycle == Lifecycle::Running
            })
        })
        .cloned()
        .collect()
}

pub(crate) async fn listed(ctx: &Ctx) -> Vec<String> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    containers
        .into_iter()
        .filter(|container| container.lifecycle == Lifecycle::Running)
        .map(|container| container.service)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Why `services` could not be brought up again on the project a change wrote, where
/// they could not.
pub(crate) async fn restarted(ctx: &Ctx, services: &[String]) -> Option<String> {
    brought_up(ctx, services, &[])
        .await
        .err()
        .map(|unrestarted| unrestarted.said())
}

/// Why a restart did not bring its services up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unrestarted {
    /// The restart was refused before or as it ran, for every service it named.
    Refused(String),
    /// The restart ran, and these services did not come up, each with why.
    Unrisen(Vec<Unran>),
}

impl Unrestarted {
    /// What it comes to, in one sentence naming each service.
    pub(crate) fn said(&self) -> String {
        match self {
            Self::Refused(because) => because.clone(),
            Self::Unrisen(unran) => unran
                .iter()
                .map(|one| format!("{} did not come up: {}", one.service, one.because))
                .collect::<Vec<_>>()
                .join("; "),
        }
    }
}

/// `services` brought up again on the project a change wrote, and each of them the engine
/// created again, with each of `started` just before, waited on until it is healthy and
/// answers.
///
/// # Errors
///
/// [`Unrestarted`], where the restart was refused or a service did not come up.
pub(crate) async fn brought_up(
    ctx: &Ctx,
    services: &[String],
    started: &[String],
) -> Result<(), Unrestarted> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let scheduled = crate::scheduled::of(ctx, &installed);
    let (owed, kept): (Vec<String>, Vec<String>) = services
        .iter()
        .cloned()
        .partition(|service| scheduled.iter().any(|one| one.service == *service));
    crate::app::scheduled::owe(ctx, &installed, Some(&owed));
    if kept.is_empty() && started.is_empty() {
        return Ok(());
    }
    let before = crate::app::engine::Containers::read(ctx).await;
    if !kept.is_empty() {
        ran(ctx, kept).await.map_err(Unrestarted::Refused)?;
    }
    let manifest = ctx.stack.manifest().map_err(|failure| {
        Unrestarted::Refused(format!(
            "whether they came up could not be asked: {failure}"
        ))
    })?;
    let unran = crate::app::engine::came_up(ctx, &manifest, &before, started).await;
    if unran.is_empty() {
        Ok(())
    } else {
        Err(Unrestarted::Unrisen(unran))
    }
}

/// `kept` started on the project as it is written, the engine recreating each whose
/// entry moved; why not, where it could not be.
async fn ran(ctx: &Ctx, kept: Vec<String>) -> Result<(), String> {
    let action = Action::Start(kept);
    let invocation = crate::app::engine::invocation_proving(ctx, &action)
        .await
        .map_err(|problem| problem.summary)?;
    crate::app::engine::before(ctx, &action, &invocation.addressed)
        .map_err(|refused| refused.summary)?;
    invocation
        .renewal
        .carried_out(ctx)
        .await
        .map_err(|refused| refused.summary)?;
    let said = match crate::app::engine::registry::ran(ctx.narrator.as_ref(), &|| {
        ctx.seams.runner.run(&invocation.command)
    })
    .await
    {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(format!(
            "the container engine would not recreate them: {}",
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    };
    crate::app::engine::halted::after(ctx, &action, &invocation.addressed).await;
    said
}
