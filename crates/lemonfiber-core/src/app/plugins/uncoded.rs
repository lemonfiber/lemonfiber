//! A part an install or an update left open, since nobody entered the code its claim takes:
//! stopped again, and said with where that code is shown and what enters it.

use std::path::Path;

use crate::app::Ctx;
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::plugin::{Installed, Placed, Proving, Verdict};

/// Each part of `would` that one of `proofs` read open for want of the code its claim takes,
/// stopped again with each service started with it, and how it stands.
pub(super) async fn stopped(ctx: &Ctx, would: &Installed, proofs: &[Proving]) -> Vec<Unsettled> {
    let mut said = Vec::new();
    for proving in proofs {
        let Some(Verdict::Open { why }) = &proving.came_to else {
            continue;
        };
        let adapter = would
            .services
            .iter()
            .find(|placed| proving.of.as_ref() == Some(&placed.service));
        let Some(adapter) = adapter else { continue };
        let part = would.upstream_of(adapter).unwrap_or(adapter);
        let (why, left) = Box::pin(crate::app::engine::first::stopped_open(
            ctx,
            &part.service,
            why,
        ))
        .await;
        let stands = if left.is_empty() {
            "stopped until its code is entered"
        } else {
            "still running, though it was to be stopped"
        };
        said.push(Unsettled {
            step: format!("{} is installed, and {stands}", part.called()),
            why,
            remedy: remedy(would, adapter, part),
        });
    }
    said
}

/// Where the code `adapter` claims `part` of `would` with is shown, and the command that enters
/// it and starts the part.
fn remedy(would: &Installed, adapter: &Placed, part: &Placed) -> Remedy {
    let codes = would.codes(adapter);
    let (shown, entering): (Vec<&str>, Vec<String>) = would
        .declared
        .secrets
        .iter()
        .filter(|secret| codes.contains(&secret.id))
        .map(|secret| {
            let setting = crate::settings::named(&would.plugin, &secret.id);
            let entering = format!("lemonfiber settings secret {setting}");
            (secret.why.as_str(), entering)
        })
        .unzip();
    Remedy::new(format!(
        "Get the code: {}. Entering it starts {}",
        shown.join("; "),
        part.called()
    ))
    .with_detail(entering.join(" and "))
}

/// The image of each service of `would` that waits for the code a part is claimed with, among
/// `waiting`, fetched, since such a code may lapse before a fetch is done. One that is not
/// fetched here is fetched by the start that follows the code.
pub(super) async fn fetched(ctx: &Ctx, would: &Installed, stack: &Path, waiting: &[String]) {
    let coded: Vec<String> = would
        .services
        .iter()
        .filter(|placed| waiting.contains(&placed.service) && !would.codes(placed).is_empty())
        .map(|placed| placed.service.clone())
        .collect();
    if !coded.is_empty() {
        super::proving::fetched(ctx, would, stack, coded).await;
    }
}
