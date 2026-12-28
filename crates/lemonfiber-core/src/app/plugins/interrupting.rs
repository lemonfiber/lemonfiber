//! What an install says, before it is agreed to, of the services it starts again to put the
//! guard they run behind on a network, and of each download under way in one of them.

use crate::app::Ctx;
use crate::plugin::Installed;

/// Say what installing `would` starts again for a guard to join a network, and what is still
/// downloading there; nothing where it starts none again.
pub(super) async fn said(ctx: &Ctx, would: &Installed) {
    let Some(document) = super::planned::document(ctx, would) else {
        return;
    };
    let services = crate::app::project::rebuilt_by(ctx, &document).await;
    if services.is_empty() {
        return;
    }
    let downloads: Vec<String> = crate::app::engine::in_flight(ctx, &[], &services)
        .await
        .into_iter()
        .map(|one| one.name)
        .collect();
    ctx.narrator
        .say(&interruption(&would.plugin, &services, &downloads))
        .await;
}

/// What installing `plugin` starts again, `services`, and interrupts, `downloads`.
fn interruption(plugin: &str, services: &[String], downloads: &[String]) -> String {
    let again = format!(
        "installing {plugin} starts {} again, to put it on a network with {plugin}",
        services.join(" and ")
    );
    if downloads.is_empty() {
        again
    } else {
        format!(
            "{again}, which interrupts what is downloading: {}",
            downloads.join(", ")
        )
    }
}

#[cfg(test)]
mod tests;
