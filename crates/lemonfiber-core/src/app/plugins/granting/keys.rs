//! The keys the core mints for a plugin's services to ask it something with, at the door each
//! was minted for, and stopping them.

use lemonfiber_contract::capabilities::metrics::render;

use crate::app::Ctx;
use crate::config::store::Failure;
use crate::error::{Diagnose as _, Problem};
use crate::plugin::{Installed, Placed};

/// Stop every key of `services`, at every door, whatever became of the one before.
///
/// # Errors
///
/// Where a key could not be taken away, which leaves it working.
pub(crate) fn stopped(ctx: &Ctx, services: &[&str]) -> Result<(), Failure> {
    let told = crate::notify::events::forgotten(ctx, services);
    let drawn = crate::automations::renderer_forgotten(ctx, services);
    told.and(drawn)
}

/// Stop every key of a service of `was` that `now` does not bring, or brings without what the
/// core mints a key for, whatever it was granted.
///
/// # Errors
///
/// Where a key could not be taken away, naming whose still works.
pub(crate) fn dropped(
    ctx: &Ctx,
    was: &Installed,
    now: Option<&Installed>,
) -> Result<(), Box<Problem>> {
    let kept: Vec<&str> = now.map(keyed).unwrap_or_default();
    let services: Vec<&str> = keyed(was)
        .into_iter()
        .filter(|service| !kept.contains(service))
        .collect();
    if services.is_empty() {
        return Ok(());
    }
    stopped(ctx, &services)
        .map_err(|failure| Box::new(still_working(&was.plugin, &services, &failure)))
}

/// Each service of `one` the core mints a key for: each that tells it what happened, or draws
/// its numbers.
fn keyed(one: &Installed) -> Vec<&str> {
    let asks = |placed: &&Placed| {
        crate::notify::events::tells(&placed.speaks).is_some()
            || lemonfiber_contract::speaks(&placed.speaks, render::CAPABILITY, render::MAJOR)
    };
    one.services
        .iter()
        .filter(asks)
        .map(|placed| placed.service.as_str())
        .collect()
}

/// What an act on `plugin` is refused with where `failure` left a key of `services` working.
fn still_working(plugin: &str, services: &[&str], failure: &Failure) -> Problem {
    let plugin = crate::text::plain(plugin);
    let services: Vec<String> = services.iter().map(|one| crate::text::plain(one)).collect();
    Problem {
        meaning: format!(
            "The key lemonfiber made for {} could not be taken away and still opens what it \
             opened, so {plugin} stays on this machine as it was.",
            services.join(", ")
        ),
        ..failure.problem()
    }
}

#[cfg(test)]
mod tests;
