//! A minted secret that only the service's own data holds, which lemonfiber cannot replace.
//!
//! Claiming a part hands its upstream an account once, and the upstream keeps it in its own
//! data. No file lemonfiber writes sets it again, and no contract asks an adapter to: a new
//! value would reach the adapter and nothing else, and the adapter could sign in no more.

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_manifest::container::Value;

use crate::app::Ctx;
use crate::credential::{Rotation, Settled};
use crate::plugin::{Installed, Placed, Secret};

/// The replacement of `installed`'s minted `secret`, called `name`, stopped with where a new
/// value comes from, where only the service's own data holds it; nothing where a file
/// lemonfiber writes sets it on the service.
pub(super) fn stopped(
    ctx: &Ctx,
    name: &str,
    installed: &Installed,
    secret: &Secret,
) -> Option<Rotation> {
    let claimed = installed.services.iter().any(|placed| {
        placed.answers(claim::CAPABILITY, claim::MAJOR) && super::hands_it(placed, &secret.id)
    });
    let set = || {
        installed
            .services
            .iter()
            .any(|placed| reads(placed, &secret.id))
            || started_on(ctx, installed, &secret.id)
    };
    (claimed && !set()).then(|| {
        let (service, plugin) = (&secret.of, &installed.plugin);
        Rotation::stopped(
            name,
            Settled::Elsewhere {
                detail: format!(
                    "{service} keeps this one in its own data, where lemonfiber put it when it \
                     claimed {service}, and lemonfiber has no way to set another there. Nothing \
                     was replaced. Only a {service} that starts afresh gets a new one, and \
                     starting afresh loses every account in it: run lemonfiber plugin remove \
                     {plugin}, delete the data it says it left, and install {plugin} again."
                ),
            },
        )
    })
}

/// Whether `placed`'s declared environment reads `secret`.
fn reads(placed: &Placed, secret: &str) -> bool {
    placed
        .fields
        .env
        .values()
        .any(|value| matches!(value, Value::Secret(read) if read.secret == secret))
}

/// Whether a starting file kept as `installed` shipped it names `secret`.
fn started_on(ctx: &Ctx, installed: &Installed, secret: &str) -> bool {
    crate::app::plugins::kept::root(ctx, &installed.plugin)
        .and_then(|kept| crate::plugin::seeding::shipped_by(installed, &kept).ok())
        .is_some_and(|shipped| {
            shipped
                .iter()
                .flat_map(|file| crate::plugin::placeholding(&file.bytes))
                .any(|one| one.secret == secret)
        })
}
