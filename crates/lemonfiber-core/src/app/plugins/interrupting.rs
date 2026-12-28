//! What installing or updating a plugin, or a start that installs several, starts again of the
//! other parts here: named in the answer it is agreed to, and said before that with how many
//! downloads it interrupts.

use futures_util::future::BoxFuture;

use crate::app::project::Act;
use crate::app::Ctx;
use crate::model::Waiting;
use crate::plugin::Installed;

/// Each running service that is not one of `would`'s own and that installing it, in place of
/// `was` on an update, stops and starts again, where `held` waits and is not started: none
/// where the act is a part of a larger one, whose own offer names them.
pub(super) fn restarts<'a>(
    ctx: &'a Ctx,
    would: &'a Installed,
    was: Option<&'a Installed>,
    held: &'a [Waiting],
) -> BoxFuture<'a, Vec<String>> {
    Box::pin(restarted(ctx, would, was, held))
}

/// What [`restarts`] answers.
async fn restarted(
    ctx: &Ctx,
    would: &Installed,
    was: Option<&Installed>,
    held: &[Waiting],
) -> Vec<String> {
    if ctx.parted {
        return Vec::new();
    }
    let held: Vec<String> = held.iter().map(|one| one.service.clone()).collect();
    let (own, starting) = super::proving::addressing(ctx, would, &held);
    let stopping = was
        .map(|was| super::proving::addressing(ctx, was, &[]).0)
        .unwrap_or_default();
    let moving = if super::guarding::guards(&would.plugin) {
        Vec::new()
    } else {
        moving(ctx).await
    };
    let act = Act {
        own,
        starting,
        stopping,
        moving,
        ..Act::default()
    };
    ending(ctx, std::slice::from_ref(would), act).await
}

/// Each running service that is not one of `parts`' own and that a start of `services`
/// installing them stops and starts again.
pub(crate) fn started_again<'a>(
    ctx: &'a Ctx,
    services: &'a [String],
    parts: &'a [Installed],
) -> BoxFuture<'a, Vec<String>> {
    Box::pin(starting(ctx, services, parts))
}

/// What [`started_again`] answers.
async fn starting(ctx: &Ctx, services: &[String], parts: &[Installed]) -> Vec<String> {
    let own: Vec<String> = parts
        .iter()
        .flat_map(|part| super::proving::addressing(ctx, part, &[]).0)
        .collect();
    let act = Act {
        starting: services.iter().chain(&own).cloned().collect(),
        own,
        moving: moving(ctx).await,
        ..Act::default()
    };
    ending(ctx, parts, act).await
}

/// Each running service `act` starts again once `parts` are installed: with the proxy
/// and each network created again.
async fn ending(ctx: &Ctx, parts: &[Installed], act: Act) -> Vec<String> {
    let Some((document, recreated)) = super::planned::ending(ctx, parts).await else {
        return Vec::new();
    };
    let act = Act {
        proxy: crate::seed::run::proxying(ctx),
        recreated,
        ..act
    };
    crate::app::project::restarted_by(ctx, &document, &act).await
}

/// Each of lemonfiber's own guards an act moves onto its plugin, or brings to another copy,
/// beside what it is about.
async fn moving(ctx: &Ctx) -> Vec<String> {
    let Ok(manifest) = super::writing::stack_manifest(ctx) else {
        return Vec::new();
    };
    super::guarding::on_offer(ctx, &manifest)
        .await
        .into_iter()
        .map(|offered| offered.service)
        .collect()
}

/// Say which `services` an act on `would` starts again and how many downloads it interrupts
/// there; nothing where it starts none again.
pub(super) async fn said(ctx: &Ctx, would: &Installed, services: &[String]) {
    if services.is_empty() {
        return;
    }
    let again = format!(
        "putting {} on starts {} again",
        would.plugin,
        services.join(", ")
    );
    crate::app::engine::said_interrupting(ctx, &again, services).await;
}

#[cfg(test)]
mod tests;
