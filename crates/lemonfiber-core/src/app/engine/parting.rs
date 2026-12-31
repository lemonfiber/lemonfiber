//! One part started or stopped on its own: a part a choice of filler takes out of its
//! form, and one it brings back.

use crate::stack::closure::{Footprint, Plan, Running};
use crate::stack::compose::{build, Action};

use super::super::Ctx;

/// Start `service` of the project in `stack` where `running`, with each service it is
/// declared `with` and each declared `with` it that nothing holds back, first-starting
/// them as every start does, and stop it otherwise with each declared `with` it, answering
/// why not where it could not be. A start takes away first each stopped container tied to a
/// network that went.
///
/// # Errors
///
/// Why, where a start is refused before it runs, or where the engine refused.
pub(crate) async fn ran(
    ctx: &Ctx,
    stack: &std::path::Path,
    service: &str,
    running: bool,
) -> Result<(), String> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let held = (ctx.stack.manifest().ok()).map(|manifest| super::holding::held_now(ctx, &manifest));
    let unstartable = |one: &str| running && held.as_ref().is_none_or(|held| held(one));
    let named =
        super::accompanied::besides(&[service.to_owned()], running, &installed, &unstartable);
    let action = if running {
        Action::Start(named.clone())
    } else {
        Action::Stop(named.clone())
    };
    let plan = Plan {
        forms: Vec::new(),
        profiles: named
            .iter()
            .flat_map(|one| crate::app::project::activating(ctx, one))
            .collect::<std::collections::BTreeSet<String>>()
            .into_iter()
            .collect(),
        services: named.clone(),
        dropped: Vec::new(),
        filtered: Vec::new(),
        footprint: Footprint::default(),
        running: Running::Unasked,
        vanished: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        offer: None,
    };
    if running {
        super::grounded::over(ctx, &named)
            .await
            .map_err(|refused| refused.summary)?;
    }
    super::before(ctx, &action, &named).map_err(|refused| refused.summary.clone())?;
    let command = build(&plan, &ctx.settings, stack, &action, ctx.environment);
    let before = super::Containers::read(ctx).await;
    if running {
        crate::app::project::let_go(ctx, &named)
            .await
            .map_err(|refused| refused.summary.clone())?;
    }
    let (ran, lost) = if running {
        let launched = super::launching::Launch::of(ctx, &named)
            .tried(&command)
            .await;
        let launched = launched.map_err(|refused| refused.summary)?;
        (launched.ran, launched.lost)
    } else {
        (stopped(ctx, &command).await, None)
    };
    let ran = match ran {
        Ok(output) if output.succeeded() => {
            super::halted::after(ctx, &action, &named).await;
            Ok(())
        }
        Ok(refused) => Err(format!(
            "the container engine refused: {}",
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    };
    let first = super::first::started(ctx, &before, &named).await;
    let ran = lost.map_or(ran, |lost| Err(lost.summary));
    super::first::refusal(&first).map_or(ran, Err)
}

/// What `command`, which stops something, came to.
async fn stopped(
    ctx: &Ctx,
    command: &[String],
) -> Result<crate::ports::process::Output, super::registry::Unrun> {
    super::registry::ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(command)).await
}
