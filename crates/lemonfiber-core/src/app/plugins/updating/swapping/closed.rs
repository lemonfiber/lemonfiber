//! Removing again whoever was removed since the data coming back was copied, before the
//! household can reach the service that holds the accounts.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::{identity::source, proxy::front};
use lemonfiber_manifest::Manifest;

use super::super::super::aside::Returning;
use super::super::super::proving;
use crate::app::Ctx;
use crate::plugin::Installed;

/// The project a service is started from while only this machine may reach it.
const CLOSED: &str = "closed.yml";

/// How often a service that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// Remove again each member `returning` says was removed since its data was copied, where
/// `would` holds the household's accounts: started on this machine's own interface alone,
/// with whatever fronts the stack stopped for the while.
///
/// # Errors
///
/// Why somebody could not be removed again, in the operator's words.
pub(super) async fn withdrawn(
    ctx: &Ctx,
    returning: &Returning<'_>,
    (would, stack, held): (&Installed, &Path, &[String]),
    manifest: &Manifest,
) -> Result<(), String> {
    let gone = &returning.aside.withdrawn;
    if gone.is_empty() || !holds_accounts(would) {
        return Ok(());
    }
    let fronts = crate::app::targets::fillers_here(ctx, manifest)
        .filling(front::CAPABILITY)
        .map(|(filler, _)| vec![filler.id.clone()])
        .unwrap_or_default();
    let fronting = crate::settings::running(ctx, &fronts).await?;
    if !fronting.is_empty() {
        crate::settings::paused(ctx, &fronting).await?;
    }
    let at = stack.join(CLOSED);
    let removed = removed(ctx, (would, stack, held, &at), manifest, gone).await;
    let _ = std::fs::remove_file(&at);
    if !fronting.is_empty() {
        let _ = crate::settings::resumed(ctx, &fronting, &fronting).await;
    }
    removed.map_err(|why| {
        format!(
            "people removed from the household since this data was copied are in it again, and \
             they could not be removed from it: {why}"
        )
    })
}

/// Whether a service of `installed` holds the household's accounts.
pub(in crate::app::plugins) fn holds_accounts(installed: &Installed) -> bool {
    let provided = |capability: &String| capability == source::CAPABILITY;
    let mut services = installed.services.iter();
    services.any(|placed| placed.provides.iter().any(provided))
}

/// [`withdrawn`], with the services started from the project written at `at`.
///
/// # Errors
///
/// Why not all of `gone` are out.
async fn removed(
    ctx: &Ctx,
    (would, stack, held, at): (&Installed, &Path, &[String], &Path),
    manifest: &Manifest,
    gone: &[String],
) -> Result<(), String> {
    let services: Vec<&str> = would
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .collect();
    let project = crate::app::project::held(ctx).unwrap_or_default();
    crate::config::store::write(at, &crate::project::document::closed(&project, &services))
        .map_err(|why| why.to_string())?;
    if let Some(why) = proving::up_from(ctx, would, stack, held, Some(at)).await {
        return Err(why);
    }
    let (server, household) = answering(ctx, manifest)
        .await
        .ok_or("the service that holds the accounts did not answer")?;
    for member in household.iter().filter(|one| gone.contains(&one.id)) {
        server
            .withdraw(&member.id)
            .await
            .map_err(|why| format!("{}: {why}", member.name))?;
    }
    Ok(())
}

/// The service that holds the accounts, once it answers, with who it holds; nothing where it
/// did not within the time a start waits.
async fn answering(
    ctx: &Ctx,
    manifest: &Manifest,
) -> Option<(Arc<dyn source::Fills>, Vec<crate::ports::service::Member>)> {
    let deadline = ctx.seams.clock.now() + ctx.patience;
    loop {
        if let Some(server) = crate::app::targets::identity(ctx, manifest).await {
            if let Ok(household) = server.household().await {
                return Some((server, household));
            }
        }
        if ctx.seams.clock.now() >= deadline {
            return None;
        }
        tokio::time::sleep(POLL).await;
    }
}

#[cfg(test)]
mod tests;
