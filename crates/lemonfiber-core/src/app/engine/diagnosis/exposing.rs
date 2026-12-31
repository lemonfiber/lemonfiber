//! Which services the stack publishes on this machine alone, and whether the engine is one
//! Docker says may let others reach them.

use std::net::IpAddr;

use lemonfiber_manifest::{Bind, Manifest};

use crate::app::Ctx;
use crate::config::LAN_BIND_KEY;
use crate::doctor::exposure::ExposureCheck;
use crate::error::Problem;
use crate::plugin::{Installed, Reached};
use crate::project::entry::stack_publishes;

/// The check of the engine over what `manifest` and what is installed beside it publish.
pub(super) fn exposure(ctx: &Ctx, manifest: &Manifest) -> ExposureCheck {
    let register = crate::app::plugins::read_or_empty(ctx);
    ExposureCheck::new(
        ctx.seams.runner.clone(),
        ctx.settings.docker.clone(),
        alone(
            manifest,
            register.installed(),
            &ctx.settings.exposed,
            household_is_here(ctx),
        ),
    )
}

/// What Docker says of the engine's version, where setup has to warn of it.
pub(crate) async fn warned(ctx: &Ctx) -> Option<Problem> {
    let manifest = ctx.stack.manifest().ok()?;
    exposure(ctx, &manifest).warned().await
}

/// Whether the operator keeps the household's own services on this machine too.
fn household_is_here(ctx: &Ctx) -> bool {
    ctx.settings
        .env_file
        .as_deref()
        .and_then(|path| crate::config::store::read(path).ok())
        .and_then(|file| file.get(LAN_BIND_KEY)?.trim().parse::<IpAddr>().ok())
        .is_some_and(|address| address.is_loopback())
}

/// Each service published on this machine alone, by its name, in the order declared: none the
/// household reaches, unless `household_is_here`, and none the operator `exposed`.
fn alone(
    manifest: &Manifest,
    installed: &[Installed],
    exposed: &[(String, String)],
    household_is_here: bool,
) -> Vec<String> {
    let shipped = manifest
        .services
        .iter()
        .filter(|one| !crate::project::moved_in_place(installed, &one.id))
        .filter(|one| stack_publishes(one))
        .map(|one| (&one.id, one.name.as_str(), one.bind == Some(Bind::Lan)));
    let beside = installed
        .iter()
        .flat_map(|plugin| &plugin.services)
        .filter(|one| one.publishes())
        .map(|one| {
            let household = matches!(
                one.reached,
                Some(Reached::Household { .. } | Reached::Proxied { .. })
            );
            (&one.service, one.called(), household)
        });
    shipped
        .chain(beside)
        .filter(|(_, _, household)| household_is_here || !household)
        .filter(|(id, _, _)| !exposed.iter().any(|(one, _)| one == *id))
        .map(|(_, name, _)| name.to_owned())
        .collect()
}

#[cfg(test)]
mod tests;
