//! The services an update had to start that did not run before it, to prove the release or the
//! copy each moved to: stopped again once it is done, so an update starts nothing for a
//! household that was not running it; and the containers a stop of the project does not
//! reach, stopped for as long as the backup takes.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use super::staging::whole;
use crate::app::{engine, Ctx};
use crate::backup::run as backup;
use crate::error::{Problem, Remedy};
use crate::model::Unsettled;
use crate::ports::docker::{Container, Lifecycle};
use crate::stack::compose::Action;

/// Each container of the project the engine still runs whose service the project written now
/// from `manifest` does not declare, so no stop of the project reached it: stopped, and to be
/// started again once the backup is made.
async fn parked(ctx: &Ctx, manifest: &Manifest) -> Vec<Container> {
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    let left: Vec<Container> = running
        .unwrap_or_default()
        .into_iter()
        .filter(|container| container.lifecycle == Lifecycle::Running)
        .collect();
    let declared = engine::declaring(ctx, manifest);
    let mut parked = Vec::new();
    for container in left {
        if !declared.contains(&container.service) && told(ctx, "stop", &container.id).await {
            parked.push(container);
        }
    }
    parked
}

/// Start each of `parked` again; each that does not run again, with why and what to do about
/// it. One tied to a network that went is left as it is, since the project declares nothing to
/// create it from.
async fn unparked(ctx: &Ctx, parked: &[Container]) -> Vec<Unsettled> {
    let services: Vec<String> = parked.iter().map(|one| one.service.clone()).collect();
    let loose = crate::app::project::loose(ctx, &services, &[]).await;
    let mut down = Vec::new();
    for container in parked {
        let tied = loose.iter().any(|one| one.service == container.service);
        if tied || !told(ctx, "start", &container.id).await {
            down.push(left_down(ctx, container, tied));
        }
    }
    down
}

/// What is said of `container`, stopped for the backup and not running again: `tied` to a
/// network that went, or refused by the engine.
fn left_down(ctx: &Ctx, container: &Container, tied: bool) -> Unsettled {
    let (why, remedy) = if tied {
        (
            "it was stopped for the backup, and a network it was on is gone, so the engine would \
             not start it. What it stored stays",
            Remedy::new("Create it again with what made it, or take it away if nothing needs it"),
        )
    } else {
        let mut start = ctx.settings.docker.command();
        start.extend(["start".to_owned(), container.id.clone()]);
        (
            "it was stopped for the backup, and the engine would not start it again",
            Remedy::new("Start it, and read what the engine says")
                .with_detail(crate::shell::here(&start)),
        )
    };
    Unsettled {
        step: format!(
            "starting {} again, which the stack no longer holds",
            container.service
        ),
        why: why.to_owned(),
        remedy,
    }
}

/// The backup of a stack that this act holds and that was stopped for it, `ran` being the
/// services that ran before, with each container the project does not declare that was stopped
/// for it and does not run again.
///
/// # Errors
///
/// Where it was refused or would not write, once each of `ran` is started again: that
/// everything runs as before, or which of them does not.
pub(super) async fn captured(
    ctx: &Ctx,
    claim: &engine::Claim,
    manifest: &Manifest,
    ran: &BTreeSet<String>,
) -> Result<(backup::Report, Vec<Unsettled>), Box<Problem>> {
    let parked = parked(ctx, manifest).await;
    let captured = backup::within(ctx, claim, None).await;
    let left = unparked(ctx, &parked).await;
    let cause = match captured {
        Ok(report) => return Ok((report, left)),
        Err(cause) => cause,
    };
    for one in &left {
        let said = format!("{}: {}", one.step, one.why);
        ctx.narrator.say(&said).await;
    }
    let returning = engine::returning(ctx, manifest, ran.iter().cloned());
    if !returning.is_empty() {
        if let Err(refused) = whole(ctx, &Action::Start(returning)).await {
            ctx.narrator.say(&refused.summary).await;
        }
    }
    let living = engine::Containers::read(ctx).await.living();
    let down: Vec<String> = ran.difference(&living).cloned().collect();
    Err(Box::new(if down.is_empty() {
        super::nothing_updated(*cause)
    } else {
        super::left_down(&down, *cause)
    }))
}

/// Whether the engine did `verb` to `container`.
async fn told(ctx: &Ctx, verb: &str, container: &str) -> bool {
    let mut command = ctx.settings.docker.command();
    command.extend([verb.to_owned(), container.to_owned()]);
    matches!(ctx.seams.runner.run(&command).await, Ok(output) if output.succeeded())
}

/// Each service running now; nothing where the engine cannot say.
pub(super) async fn running(ctx: &Ctx) -> Option<BTreeSet<String>> {
    let held = engine::Containers::read(ctx).await;
    (!held.unread()).then(|| held.living())
}

/// Stop each service running now that belongs with none of `before`, those running before
/// the update; which of them stopped, and none where the engine could not say what ran.
pub(super) async fn stopped_again(
    ctx: &Ctx,
    manifest: &Manifest,
    before: Option<BTreeSet<String>>,
) -> Vec<String> {
    let Some((before, now)) = before.zip(running(ctx).await) else {
        return Vec::new();
    };
    let kept = engine::belonging(ctx, manifest, &before);
    let idle: Vec<String> = now.difference(&kept).cloned().collect();
    if idle.is_empty() || whole(ctx, &Action::Stop(idle.clone())).await.is_err() {
        return Vec::new();
    }
    let left = running(ctx).await.unwrap_or_default();
    idle.into_iter()
        .filter(|service| !left.contains(service))
        .collect()
}

#[cfg(test)]
mod tests;
