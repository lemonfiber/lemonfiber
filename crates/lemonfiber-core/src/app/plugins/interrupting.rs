//! What installing or updating a plugin starts again of the other parts here: named in the
//! answer it is agreed to, and said before that with how many downloads it interrupts.

use crate::app::project::Act;
use crate::app::Ctx;
use crate::model::Waiting;
use crate::plugin::Installed;

/// Each running service that is not one of `would`'s own and that installing it, in place of
/// `was` on an update, stops and starts again, where `held` waits and is not started: none
/// where the act is a part of a larger one, whose own offer answers for it.
pub(super) async fn restarts(
    ctx: &Ctx,
    would: &Installed,
    was: Option<&Installed>,
    held: &[Waiting],
) -> Vec<String> {
    if ctx.parted {
        return Vec::new();
    }
    let Some(document) = super::planned::document(ctx, would) else {
        return Vec::new();
    };
    let held: Vec<String> = held.iter().map(|one| one.service.clone()).collect();
    let (own, starting) = super::proving::addressed(ctx, would, &held);
    let act = Act {
        own,
        starting,
        stopping: was
            .map(|was| super::proving::addressed(ctx, was, &[]).0)
            .unwrap_or_default(),
        proxy: crate::seed::run::proxying(ctx),
    };
    crate::app::project::restarted_by(ctx, &document, &act).await
}

/// Say which `services` an act on `would` starts again and how many downloads it interrupts
/// there; nothing where it starts none again.
pub(super) async fn said(ctx: &Ctx, would: &Installed, services: &[String]) {
    if services.is_empty() {
        return;
    }
    let downloads = crate::app::engine::in_flight(ctx, &[], services)
        .await
        .len();
    ctx.narrator
        .say(&interruption(&would.plugin, services, downloads))
        .await;
}

/// What an act on `plugin` starts again, `services`, and how many `downloads` it interrupts.
fn interruption(plugin: &str, services: &[String], downloads: usize) -> String {
    let again = format!("putting {plugin} on starts {} again", services.join(", "));
    match downloads {
        0 => again,
        1 => format!("{again}, which interrupts 1 download"),
        many => format!("{again}, which interrupts {many} downloads"),
    }
}

#[cfg(test)]
mod tests;
