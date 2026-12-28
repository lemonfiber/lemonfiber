//! Removing again whoever was removed since the data coming back was copied, before the
//! household can reach the service that holds the accounts.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::{identity::source, proxy::front, stream::guard};
use lemonfiber_manifest::Manifest;

use super::super::super::aside::Returning;
use super::super::super::proving;
use crate::app::Ctx;
use crate::plugin::Installed;

/// The project a service is started from while only this machine may reach it.
const CLOSED: &str = "closed.yml";

/// How often a service that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// What a service that leads the household to another fills.
const LEADING: [&str; 2] = [front::CAPABILITY, guard::CAPABILITY];

/// Remove again each member `returning` says was removed since its data was copied, where
/// `would` holds the household's accounts: started on this machine's own interface alone,
/// with whatever leads the household there stopped until nobody of them is left. Where they
/// could not all be removed, what stopped is in `shut`, for [`opened`].
///
/// # Errors
///
/// Why somebody could not be removed again, in the operator's words.
pub(super) async fn withdrawn(
    ctx: &Ctx,
    returning: &Returning<'_>,
    (would, stack, held): (&Installed, &Path, &[String]),
    (manifest, shut): (&Manifest, &mut Vec<String>),
) -> Result<(), String> {
    let gone = &returning.aside.withdrawn;
    if gone.is_empty() || !holds_accounts(would) {
        return Ok(());
    }
    let installed = crate::app::plugins::read_or_empty(ctx);
    let leading = leading(manifest, installed.installed());
    *shut = crate::settings::running(ctx, &leading).await?;
    if !shut.is_empty() {
        crate::settings::paused(ctx, shut).await?;
    }
    let at = stack.join(CLOSED);
    let removed = removed(ctx, (would, stack, held, &at), manifest, gone).await;
    let _ = std::fs::remove_file(&at);
    removed.map_err(|why| {
        format!(
            "people removed from the household since this data was copied are in it again, and \
             they could not be removed from it: {why}"
        )
    })?;
    let _ = opened(ctx, shut, true).await;
    shut.clear();
    Ok(())
}

/// Each service that leads the household to another: of the stack's own, and every service
/// of a plugin one of whose services does.
fn leading(manifest: &Manifest, installed: &[Installed]) -> Vec<String> {
    let leads = |provides: &[String]| provides.iter().any(|one| LEADING.contains(&one.as_str()));
    let own = manifest.services.iter().filter(|one| leads(&one.provides));
    let brought = installed
        .iter()
        .filter(|one| one.services.iter().any(|placed| leads(&placed.provides)))
        .flat_map(|one| &one.services);
    own.map(|one| one.id.clone())
        .chain(brought.map(|placed| placed.service.clone()))
        .collect()
}

/// Start each of `shut` again where the version it leads to is on, as `on` says, and leave
/// each stopped where it is not: what does not run of them, with why.
pub(super) async fn opened(ctx: &Ctx, shut: &[String], on: bool) -> Option<String> {
    if shut.is_empty() {
        return None;
    }
    if !on {
        return Some(format!(
            "What leads the household there stays stopped too: {}; {} up starts it once the \
             version before is on again",
            shut.join(", "),
            crate::PRODUCT
        ));
    }
    let unrisen: Vec<String> = crate::settings::resumed(ctx, shut, shut)
        .await
        .iter()
        .map(|(service, why)| format!("{service}: {}", crate::settings::unrisen(service, why)))
        .collect();
    (!unrisen.is_empty()).then(|| unrisen.join("; "))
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
