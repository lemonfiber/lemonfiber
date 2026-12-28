//! The keys the core mints for a plugin's services to ask it something with, at the door each
//! was minted for: which services hold one, and stopping them.

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::config::store::Failure;
use crate::credential::{CoreKey, Opens};
use crate::error::{Diagnose as _, Problem};
use crate::plugin::{Installed, CORE};

/// Every key the core made for a service of `installed`, beside `stack`, that opens anything.
///
/// # Errors
///
/// Where the keys cannot be read.
pub(crate) fn held(
    ctx: &Ctx,
    stack: &Manifest,
    installed: &[Installed],
) -> Result<Vec<CoreKey>, Box<Problem>> {
    let unread = |failure: Failure| Box::new(failure.problem());
    let telling = crate::notify::events::keyed(ctx).map_err(unread)?;
    let drawing = crate::automations::renderer_keyed(ctx).map_err(unread)?;
    let unmanaged = crate::seed::run::unmanaged(ctx, stack, installed);
    let mut held = Vec::new();
    for one in installed {
        for service in one.services.iter().map(|placed| &placed.service) {
            let opening = [
                (telling.contains(service), Opens::Events),
                (drawing.as_ref() == Some(service), Opens::Metrics),
            ];
            held.extend(
                opening
                    .into_iter()
                    .filter(|(keyed, _)| *keyed)
                    .map(|(_, opens)| CoreKey {
                        plugin: one.plugin.clone(),
                        service: service.clone(),
                        opens,
                        managed: !unmanaged.contains(service),
                        revoke: crate::plugin::revoke_command(&one.plugin, CORE),
                    }),
            );
        }
    }
    Ok(held)
}

/// Stop every key of `services`, at every door, whatever became of the one before.
///
/// # Errors
///
/// Where a key could not be taken away.
pub(crate) fn ended(ctx: &Ctx, services: &[&str]) -> Result<(), Failure> {
    let told = crate::notify::events::forgotten(ctx, services);
    let drawn = crate::automations::renderer_forgotten(ctx, services);
    told.and(drawn)
}

/// A service and what a key of it opens.
type Keyed<'a> = (&'a str, Opens);

/// Stop each of `keys`, every one of them `plugin`'s.
///
/// # Errors
///
/// Where a key could not be taken away, naming whose may still work.
pub(crate) fn revoked(ctx: &Ctx, plugin: &str, keys: &[CoreKey]) -> Result<(), Box<Problem>> {
    let keyed: Vec<Keyed<'_>> = keys
        .iter()
        .map(|key| (key.service.as_str(), key.opens))
        .collect();
    stopped(ctx, plugin, &keyed)
}

/// Stop every key of a service of `was` that `now` does not bring, or brings without what the
/// core mints a key for, whatever it was granted.
///
/// # Errors
///
/// Where a key could not be taken away, naming whose may still work.
pub(crate) fn dropped(
    ctx: &Ctx,
    was: &Installed,
    now: Option<&Installed>,
) -> Result<(), Box<Problem>> {
    let kept: Vec<Keyed<'_>> = now.map(asking).unwrap_or_default();
    let gone: Vec<Keyed<'_>> = asking(was)
        .into_iter()
        .filter(|one| !kept.contains(one))
        .collect();
    stopped(ctx, &was.plugin, &gone)
}

/// Each service of `one` the core mints a key for, with what it opens: telling the core what
/// happened, or reading its numbers.
fn asking(one: &Installed) -> Vec<Keyed<'_>> {
    let mut asking = Vec::new();
    for placed in &one.services {
        let service = placed.service.as_str();
        if crate::notify::events::tells(&placed.speaks).is_some() {
            asking.push((service, Opens::Events));
        }
        if lemonfiber_contract::speaks(&placed.speaks, render::CAPABILITY, render::MAJOR) {
            asking.push((service, Opens::Metrics));
        }
    }
    asking
}

/// Stop each of `keys`, `plugin`'s, at the door it opens, whatever became of the other door.
///
/// # Errors
///
/// Where one could not be taken away, naming the services at that door.
fn stopped(ctx: &Ctx, plugin: &str, keys: &[Keyed<'_>]) -> Result<(), Box<Problem>> {
    let at = |door: Opens| -> Vec<&str> {
        keys.iter()
            .filter(|(_, opens)| *opens == door)
            .map(|(service, _)| *service)
            .collect()
    };
    let (telling, drawing) = (at(Opens::Events), at(Opens::Metrics));
    let told = forgotten(crate::notify::events::forgotten, ctx, plugin, &telling);
    let drawn = forgotten(
        crate::automations::renderer_forgotten,
        ctx,
        plugin,
        &drawing,
    );
    told.and(drawn)
}

/// Have `forgetting` forget the key of each of `services`, `plugin`'s, nothing asked of it where
/// there are none.
fn forgotten(
    forgetting: fn(&Ctx, &[&str]) -> Result<(), Failure>,
    ctx: &Ctx,
    plugin: &str,
    services: &[&str],
) -> Result<(), Box<Problem>> {
    if services.is_empty() {
        return Ok(());
    }
    forgetting(ctx, services)
        .map_err(|failure| Box::new(may_still_work(plugin, services, &failure)))
}

/// What an act on `plugin` is refused with where `failure` left a key of `services` standing.
fn may_still_work(plugin: &str, services: &[&str], failure: &Failure) -> Problem {
    let services: Vec<String> = services.iter().map(|one| crate::text::plain(one)).collect();
    Problem {
        meaning: format!(
            "The key lemonfiber made for {} could not be taken away and may still open what it \
             opened. {} stays on this machine.",
            services.join(", "),
            crate::text::plain(plugin)
        ),
        ..failure.problem()
    }
}

#[cfg(test)]
mod tests;
