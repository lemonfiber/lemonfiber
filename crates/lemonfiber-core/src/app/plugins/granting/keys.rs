//! The keys the core mints for a plugin's services to ask it something with, at the door each
//! was minted for: which services hold one, and stopping them.

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_manifest::Manifest;

use crate::app::putting_back::Noted;
use crate::app::Ctx;
use crate::config::store::Failure;
use crate::credential::{CoreKey, CoreKeys, Opens};
use crate::error::{Diagnose as _, Problem};
use crate::plugin::{Installed, CORE};

/// What a service put back without the key it asks lemonfiber something with needs.
const KEYLESS: &str = "it holds no key lemonfiber answers to: lemonfiber seed makes it one";

/// What such a service is left as where the operator declared it unmanaged.
const KEYLESS_BY_HAND: &str = "it holds no key lemonfiber answers to, and you declared it \
                               unmanaged, so lemonfiber makes it none";

/// Every key the core made that opens anything, by what the files of keys hold, whether or not
/// a plugin of `installed`, beside `stack`, brings its service: with why each file that could not
/// be read could not.
pub(crate) fn held(ctx: &Ctx, stack: &Manifest, installed: &[Installed]) -> CoreKeys {
    let unmanaged = crate::seed::run::unmanaged(ctx, stack, installed);
    let files = [
        (crate::notify::events::keyed(ctx), Opens::Events),
        (crate::automations::renderer_keyed(ctx), Opens::Metrics),
    ];
    let mut held = Vec::new();
    let mut unread = Vec::new();
    for (services, opens) in files {
        match services {
            Ok(services) => held.extend(services.into_iter().map(|service| {
                let plugin = bringing(installed, &service);
                CoreKey {
                    managed: plugin.is_some() && !unmanaged.contains(&service),
                    revoke: crate::plugin::revoke_command(plugin.unwrap_or(&service), CORE),
                    plugin: plugin.map(str::to_owned),
                    service,
                    opens,
                }
            })),
            Err(failure) => {
                let problem = failure.problem();
                unread.extend(
                    [Some(problem.summary), problem.detail]
                        .into_iter()
                        .flatten(),
                );
            }
        }
    }
    CoreKeys {
        held,
        unread: (!unread.is_empty()).then(|| unread.join(": ")),
    }
}

/// The plugin of `installed` that brings `service`.
fn bringing<'a>(installed: &'a [Installed], service: &str) -> Option<&'a str> {
    installed
        .iter()
        .find(|one| one.services.iter().any(|placed| placed.service == service))
        .map(|one| one.plugin.as_str())
}

/// Each key `named` drops: every one of the plugin of that name, and the one of a service of that
/// name nothing installed here brings.
///
/// # Errors
///
/// Where the keys cannot be read.
pub(crate) fn of(
    ctx: &Ctx,
    (stack, installed): (&Manifest, &[Installed]),
    named: &str,
) -> Result<Vec<CoreKey>, Box<Problem>> {
    crate::notify::events::keyed(ctx)
        .and_then(|_| crate::automations::renderer_keyed(ctx))
        .map_err(|failure| Box::new(failure.problem()))?;
    let mut held = held(ctx, stack, installed).held;
    held.retain(|key| key.plugin.as_deref().unwrap_or(&key.service) == named);
    Ok(held)
}

/// What is said of each service of `was`, put back, that is without a key it asks something with:
/// only a seed makes it one.
pub(crate) fn wanting(ctx: &Ctx, was: &Installed) -> Vec<Noted> {
    let telling = crate::notify::events::keyed(ctx).unwrap_or_default();
    let drawing = crate::automations::renderer_keyed(ctx).unwrap_or_default();
    let unmanaged = crate::seed::run::unmanaged_here(ctx);
    asking(was)
        .into_iter()
        .filter(|(service, opens)| {
            let keyed = match opens {
                Opens::Events => &telling,
                Opens::Metrics => &drawing,
            };
            !keyed.iter().any(|one| one == service)
        })
        .map(|(service, _)| Noted {
            target: service.to_owned(),
            because: if unmanaged.contains(service) {
                KEYLESS_BY_HAND.to_owned()
            } else {
                KEYLESS.to_owned()
            },
        })
        .collect()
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
