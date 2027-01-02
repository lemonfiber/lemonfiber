//! The images a start creates containers again on, fetched before any container is taken
//! away: one a registry refuses leaves every container as it is. The images of a project not
//! written yet are fetched the same way, each by the reference it names.

use crate::app::Ctx;
use crate::app::engine::registry::{Running, Unrun, ran, ran_of};
use crate::app::engine::{fetching_refusal, fetching_refused, narrated};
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
    let wanted = super::read(ctx);
    let runs = |service: &String| wanted.get(service)?.image.clone();
    let missing = missing(ctx, going.iter().chain(beside), runs).await;
    if missing.is_empty() {
        return Ok(());
    }
    let services: Vec<String> = missing.into_iter().map(|(service, _)| service).collect();
    let command = super::super::handing::aimed(ctx, &services, &Action::Pull(services.clone()));
    pulled(ctx, &services, &command, None)
        .await
        .map_err(|refused| leaving(refused, going))
}

/// Fetch each image that is not on this machine of `services`, as the project `document` not
/// written yet and the operator's overlays name them.
///
/// # Errors
///
/// Where fetching is switched off and one is not here, or one could not be fetched.
pub(crate) async fn fetched_ahead(
    ctx: &Ctx,
    document: &str,
    services: &[String],
) -> Result<(), Box<Problem>> {
    let overlays = super::overlays(ctx);
    let wanted = crate::project::document::written(document, &overlays, &ctx.settings.project);
    let runs = |service: &String| wanted.get(service)?.image.clone();
    for (service, image) in missing(ctx, services.iter(), runs).await {
        let mut command = ctx.settings.docker.command();
        command.extend(["pull".to_owned(), image.clone()]);
        pulled(ctx, &[service], &command, Some(&image)).await?;
    }
    Ok(())
}

/// Run `command`, which fetches the images of `services`, or only `image` where it names one,
/// again while a registry refuses one for its rate limit or one pinned by its digest could not
/// be fetched.
///
/// # Errors
///
/// Where fetching is switched off, or they could not be fetched.
async fn pulled(
    ctx: &Ctx,
    services: &[String],
    command: &[String],
    image: Option<&str>,
) -> Result<(), Box<Problem>> {
    if fetching_refused(ctx, &Action::Pull(services.to_vec())) {
        return Err(Box::new(fetching_refusal()));
    }
    let narrator = ctx.narrator.as_ref();
    let running: &Running<'_> = &|| Box::pin(narrated(ctx, command, false));
    let came_to = match image {
        Some(image) => ran_of(narrator, image, running).await,
        None => ran(narrator, running).await,
    };
    let why = match came_to {
        Ok(output) if output.succeeded() => return Ok(()),
        Ok(refused) => refused.stderr.trim().to_owned(),
        Err(Unrun::Throttled(problem)) => return Err(problem),
        Err(why) => why.to_string(),
    };
    Err(Box::new(Problem::new(
        CONTAINER_NOT_RENEWED,
        format!(
            "The images of {} could not be fetched, so nothing was changed",
            services.join(", ")
        ),
        "lemonfiber fetches each image a start or an update needs before it takes away or stops a \
         container.",
        Remedy::new("Put right what the registry said, then run the same command again"),
    )
    .with_detail(why)))
}

/// Each of `services` whose image, as `runs` names it, the engine says is not on this machine,
/// with that image, each image once.
async fn missing<'a>(
    ctx: &Ctx,
    services: impl Iterator<Item = &'a String>,
    runs: impl Fn(&String) -> Option<String>,
) -> Vec<(String, String)> {
    let mut missing: Vec<(String, String)> = Vec::new();
    for (service, image) in services.filter_map(|one| Some((one.clone(), runs(one)?))) {
        if !missing.iter().any(|(_, held)| *held == image)
            && matches!(ctx.seams.images.identified(&image).await, Ok(None))
        {
            missing.push((service, image));
        }
    }
    missing
}

/// `refused`, saying that the containers of `going` were left as they are.
fn leaving(mut refused: Box<Problem>, going: &[String]) -> Box<Problem> {
    refused.meaning = format!(
        "{} Nothing was taken away first: the containers of {} are as they were, and each that \
         was running still runs.",
        refused.meaning,
        going.join(", ")
    );
    refused
}
