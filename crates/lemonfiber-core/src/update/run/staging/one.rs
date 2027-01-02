//! Moving one service onto its pin, and waiting for it to answer there.

use lemonfiber_manifest::Manifest;

use crate::app::{Ctx, engine};
use crate::docker::survey_beside;
use crate::error::Problem;
use crate::stack::compose::Action;
use crate::update::Ending;

use super::Step;

/// How often a started service is asked whether it is answering yet.
const POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// Let go of what a start of `service` addresses, and take away first each container
/// `step`'s start creates again.
///
/// # Errors
///
/// Where what the start addresses could not be let go of, or a container it creates again
/// could not be taken away.
async fn readied(ctx: &Ctx, step: &Step, service: &[String]) -> Result<(), Box<Problem>> {
    engine::before(ctx, &Action::Start(service.to_vec()), service)?;
    step.renewal.carried_out(ctx).await.map(drop)
}

/// Move one service onto its pin, and find out whether it came back: one whose container could
/// not go yet is started as it was, which halts nothing.
pub(super) async fn one(ctx: &Ctx, manifest: &Manifest, step: &Step) -> (Ending, Option<String>) {
    let service = std::slice::from_ref(&step.change.service);
    let before = ctx.carrying.left().len();
    if let Err(refused) = readied(ctx, step, service).await {
        return (Ending::NotFetched, Some(refused.summary));
    }
    let mut since = ctx.carrying.left().into_iter().skip(before);
    let left = since
        .find(|one| one.service == step.change.service)
        .map(|one| one.said());
    match ctx
        .seams
        .runner
        .run(&crate::app::project::without(ctx, &step.argv))
        .await
    {
        Err(failure) => (Ending::NotFetched, Some(failure.to_string())),
        Ok(output) if !output.succeeded() => (Ending::NotFetched, Some(refusal(&output))),
        Ok(_) if left.is_some() => (Ending::LeftAsItWas, left),
        Ok(_) => answering(ctx, manifest, &step.change.service).await,
    }
}

/// What Compose said when it would not bring a service up.
///
/// Its own words, whichever stream they arrived on: a pull that could not reach the
/// registry writes to one and a compose file it will not accept writes to the other,
/// and an operator needs whichever of them there is.
fn refusal(output: &crate::ports::process::Output) -> String {
    let said = output.stderr.trim();
    if said.is_empty() {
        return output.stdout.trim().to_owned();
    }
    said.to_owned()
}

/// Wait for one service to be answering on its new image, or say why it is not.
///
/// One service rather than the whole plan, which is what makes this a staged update
/// at all: the rest of the stack is deliberately still down, and a wait that counted
/// it would time out on the services this run has not reached yet.
async fn answering(ctx: &Ctx, manifest: &Manifest, service: &str) -> (Ending, Option<String>) {
    let profiles: Vec<String> = manifest
        .services
        .iter()
        .filter(|one| one.id == service)
        .map(|one| one.profile.clone())
        .collect();
    let deadline = ctx.seams.clock.now() + ctx.patience;
    let beside = crate::app::plugins::read_beside(ctx, manifest);
    loop {
        let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
            return (
                Ending::NotStarted,
                Some("the container engine stopped answering".to_owned()),
            );
        };
        let seen = survey_beside(
            manifest,
            &beside,
            &profiles,
            &containers,
            &engine::halted::load(ctx),
            ctx.settings.supported(),
        );
        let state = seen
            .iter()
            .find(|one| one.id == service)
            .map(|one| one.state);
        match state {
            Some(state) if state.settled() && !state.wants_attention() => {
                return (Ending::Updated, None);
            }
            Some(state) if state.settled() => {
                return (
                    Ending::NotStarted,
                    Some("it started on the new image and is not working".to_owned()),
                );
            }
            _ => {}
        }
        if ctx.seams.clock.now() >= deadline {
            return (
                Ending::NotStarted,
                Some("it did not finish starting".to_owned()),
            );
        }
        tokio::time::sleep(POLL).await;
    }
}
