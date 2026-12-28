//! The images a start creates containers again on, fetched before any container is taken
//! away: one a registry refuses leaves every container as it is.

use crate::app::engine::registry::{ran, Unrun};
use crate::app::engine::{fetching_refusal, fetching_refused, narrated};
use crate::app::Ctx;
use crate::error::codes::stack::CONTAINER_NOT_RENEWED;
use crate::error::{Problem, Remedy};
use crate::stack::compose::Action;

/// Fetch each image that is not on this machine of `going`, whose containers are created
/// again, and of `beside`, which start with them; nothing is asked where every one is here.
///
/// # Errors
///
/// Where fetching is switched off and one is not here, or one could not be fetched, naming the
/// containers left as they are.
pub(crate) async fn fetched(
    ctx: &Ctx,
    going: &[String],
    beside: &[String],
) -> Result<(), Box<Problem>> {
    let missing = missing(ctx, going, beside).await;
    if missing.is_empty() {
        return Ok(());
    }
    let action = Action::Pull(missing.clone());
    if fetching_refused(ctx, &action) {
        return Err(leaving(fetching_refusal(), going));
    }
    let command = super::super::handing::aimed(ctx, &missing, &action);
    let came_to = ran(ctx.narrator.as_ref(), &|| {
        Box::pin(narrated(ctx, &command, false))
    })
    .await;
    let why = match came_to {
        Ok(output) if output.succeeded() => return Ok(()),
        Ok(refused) => refused.stderr.trim().to_owned(),
        Err(Unrun::Throttled(problem)) => return Err(leaving(*problem, going)),
        Err(why) => why.to_string(),
    };
    let unfetched = Problem::new(
        CONTAINER_NOT_RENEWED,
        format!(
            "The images of {} could not be fetched, so nothing was started",
            missing.join(", ")
        ),
        "lemonfiber fetches each image a start needs before it takes away a container to create \
         it again.",
        Remedy::new("Put right what the registry said, then start again"),
    )
    .with_detail(why);
    Err(leaving(unfetched, going))
}

/// Each of `going` and of `beside` whose image the engine says is not on this machine.
async fn missing(ctx: &Ctx, going: &[String], beside: &[String]) -> Vec<String> {
    let wanted = super::read(ctx);
    let mut missing: Vec<String> = Vec::new();
    for service in going.iter().chain(beside) {
        let Some(reference) = wanted.get(service).and_then(|one| one.image.as_deref()) else {
            continue;
        };
        if !missing.contains(service)
            && matches!(ctx.seams.images.identified(reference).await, Ok(None))
        {
            missing.push(service.clone());
        }
    }
    missing
}

/// `refused`, saying that the containers of `going` were left as they are.
fn leaving(mut refused: Problem, going: &[String]) -> Box<Problem> {
    refused.meaning = format!(
        "{} Nothing was taken away first: the containers of {} are as they were, and each that \
         was running still runs.",
        refused.meaning,
        going.join(", ")
    );
    Box::new(refused)
}
