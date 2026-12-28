//! What a reversal owes a service whose reaching the core it gave back or ended.

use super::Carried;
use crate::app::plugins::granting::reaching::keys_ended;
use crate::app::Ctx;
use crate::error::Problem;
use crate::journal::Action;
use crate::plugin::Grant;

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
        let Some((plugin, grant, service, give)) = regranted(&undo.action) else {
            continue;
        };
        if !give {
            keys_ended(ctx, std::slice::from_ref(grant), &[])?;
        }
        if leaving != Some(plugin) {
            services.push(service.to_owned());
        }
    }
    Ok(services)
}

/// The plugin, the grant, the service it lets reach the core and whether it is given, where
/// `action` gives or ends such a grant.
fn regranted(action: &Action) -> Option<(&str, &Grant, &str, bool)> {
    let Action::Regrant {
        plugin,
        grant,
        give,
    } = action
    else {
        return None;
    };
    Some((plugin, grant, grant.reaching()?, *give))
}
