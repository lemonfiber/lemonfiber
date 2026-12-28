//! What a reversal owes a service whose reaching the core it gave back or ended.

use super::Carried;
use crate::app::plugins::granting::reaching::keys_ended;
use crate::app::Ctx;
use crate::error::Problem;
use crate::journal::Action;

/// Stop the keys the core minted for each service `carried` lets reach it no more, and answer
/// each service, but one of the plugin `leaving`, whose fence is created again, opened or
/// closed.
///
/// # Errors
///
/// Where a key cannot be taken away.
pub(super) fn changed(
    ctx: &Ctx,
    carried: &Carried,
    leaving: Option<&str>,
) -> Result<Vec<String>, Box<Problem>> {
    let mut services = Vec::new();
    for undo in &carried.done {
        let Action::Regrant {
            plugin,
            grant,
            give,
        } = &undo.action
        else {
            continue;
        };
        let Some(service) = grant.reaching() else {
            continue;
        };
        if !give {
            keys_ended(ctx, std::slice::from_ref(grant), &[])?;
        }
        if leaving != Some(plugin.as_str()) {
            services.push(service.to_owned());
        }
    }
    Ok(services)
}
