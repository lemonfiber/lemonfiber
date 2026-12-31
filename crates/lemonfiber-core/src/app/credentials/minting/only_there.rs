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
use crate::ports::filesystem::Beneath;

/// The replacement of `installed`'s minted `secret`, called `name`, stopped with where a new
/// value comes from, where only the service's own data holds it, or with why that could not
/// be told; nothing where a file lemonfiber writes sets it on the service it is of.
pub(super) fn stopped(
    ctx: &Ctx,
    name: &str,
    installed: &Installed,
    secret: &Secret,
) -> Option<Rotation> {
    let claimed = installed.services.iter().any(|placed| {
        placed.answers(claim::CAPABILITY, claim::MAJOR) && super::hands_it(placed, &secret.id)
    });
    let read = installed
        .services
        .iter()
        .any(|placed| placed.service == secret.of && reads(placed, &secret.id));
    if !claimed || read {
        return None;
    }
    let (service, plugin) = (&secret.of, &installed.plugin);
    let settled = match started_on(ctx, installed, secret) {
        Ok(true) => return None,
        Ok(false) => Settled::Elsewhere {
            detail: format!(
                "{service} keeps this one in its own data, where lemonfiber put it when it \
                 claimed {service}, and lemonfiber has no way to set another there. Nothing \
                 was replaced. Only a {service} that starts afresh gets a new one, and \
                 starting afresh loses every account in it: run lemonfiber plugin remove \
                 {word}, delete the data it says it left, and install {plugin} again.",
                word = crate::shell::typed(plugin, crate::platform::HOST_OS),
            ),
        },
        Err(why) => Settled::Refused {
            detail: format!(
                "the starting files lemonfiber keeps of {plugin} could not be read, so it is \
                 not known whether a new one can be set on {service}: {why}. Nothing was \
                 replaced. {product} plugin update {word} keeps them again, also where the \
                 version stays the same.",
                product = crate::PRODUCT,
                word = crate::shell::typed(plugin, crate::platform::HOST_OS),
            )
            .into(),
        },
    };
    Some(Rotation::stopped(name, settled))
}

/// Whether `placed`'s declared environment reads `secret`.
fn reads(placed: &Placed, secret: &str) -> bool {
    placed
        .fields
        .env
        .values()
        .any(|value| matches!(value, Value::Secret(read) if read.secret == secret))
}

/// Whether a starting file the service `secret` is of was shipped, kept as `installed`
/// shipped it, names the secret; or why the kept ones cannot be read.
fn started_on(ctx: &Ctx, installed: &Installed, secret: &Secret) -> Result<bool, String> {
    let kept = crate::app::plugins::kept::root(ctx, &installed.plugin)
        .filter(|kept| {
            let manifest = kept.join(lemonfiber_bundle::MANIFEST);
            matches!(ctx.seams.confined.read(&manifest, kept), Beneath::Read(_))
        })
        .ok_or_else(|| "none are kept".to_owned())?;
    let shipped = crate::plugin::seeding::shipped_by(installed, &kept)?;
    Ok(shipped
        .iter()
        .filter(|file| file.service == secret.of)
        .flat_map(|file| crate::plugin::placeholding(&file.bytes))
        .any(|one| one.secret == secret.id))
}
