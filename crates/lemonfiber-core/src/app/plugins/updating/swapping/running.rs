//! Whether what runs of a plugin is the version that is to be on, told by the image alone,
//! since two versions may go by one number.

use std::collections::BTreeSet;

use crate::app::Ctx;
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::plugin::{Installed, Placed, told_apart};

/// What is told of the images a version runs.
pub(in crate::app::plugins::updating) struct Told {
    /// Why it is not the one on, where another image runs for it.
    pub(in crate::app::plugins::updating) other: Option<String>,
    /// That nobody could tell, where the engine did not say.
    pub(in crate::app::plugins::updating) untold: Option<Unsettled>,
}

/// The image `placed` is pinned to.
fn pinned(placed: &Placed) -> String {
    format!("{}@{}", placed.image, placed.digest)
}

/// Whether each service of `would`, the version that is to be on and not `other`, runs the
/// image it is pinned to: the project on the disk gives it that one, and its container runs
/// the one the project gives it.
pub(in crate::app::plugins::updating) async fn told(
    ctx: &Ctx,
    (would, other): (&Installed, &Installed),
) -> Told {
    let (version, _) = told_apart(would, other);
    let project = crate::app::project::held(ctx).unwrap_or_default();
    let given = |placed: &&Placed| {
        crate::project::document::image(&project, &placed.service)
            .is_some_and(|image| image != pinned(placed))
    };
    let services = |placed: &Placed| placed.service.clone();
    let all: Vec<String> = would.services.iter().map(services).collect();
    let runs = crate::app::project::images_of(ctx, &all).await;
    let not_given = would.services.iter().filter(given).map(services);
    let others: BTreeSet<String> = not_given.chain(runs.other).collect();
    let others: Vec<String> = others.into_iter().collect();
    Told {
        untold: (!runs.untold.is_empty()).then(|| unchecked(ctx, (would, &version), &runs.untold)),
        other: (!others.is_empty()).then(|| {
            format!(
                "{} does not run on the image {} {version} has",
                others.join(", "),
                would.plugin
            )
        }),
    }
}

/// That nobody could tell which image each of `services` of `would`, called `version`, runs,
/// with the command that shows it.
fn unchecked(ctx: &Ctx, (would, version): (&Installed, &str), services: &[String]) -> Unsettled {
    let plugin = &would.plugin;
    let images: Vec<String> = would
        .services
        .iter()
        .filter(|placed| services.contains(&placed.service))
        .map(|placed| format!("{} is to run {}", placed.service, pinned(placed)))
        .collect();
    let mut shows = ctx.settings.docker.command();
    shows.extend(["ps", "--no-trunc", "--filter"].map(str::to_owned));
    shows.push(format!(
        "label=com.docker.compose.project={}",
        ctx.settings.project
    ));
    Unsettled {
        step: format!("Checking which image {plugin} runs"),
        why: format!(
            "the container engine did not say it for {}, so nobody knows whether {plugin} \
             {version} is what runs",
            services.join(", ")
        )
        .into(),
        remedy: Remedy::new(format!(
            "Look at the images: {}. Where another one runs, undo this",
            images.join(", ")
        ))
        .with_detail(shows.join(" ")),
    }
}
