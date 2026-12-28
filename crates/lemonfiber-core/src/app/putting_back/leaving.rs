//! The plugin an undo leaves without the secret its services were given: its containers come
//! off the machine, as removing it takes them, and each of its files still there is written
//! without what went back.

use crate::error::Problem;
use crate::plugin::Installed;

use super::{Noted, Reversal};
use crate::app::plugins::{containers_off, still_running};
use crate::app::Ctx;

/// The plugin `leaving` as the record holds it, where it holds one.
pub(super) fn recorded(ctx: &Ctx, leaving: Option<&str>) -> Option<Installed> {
    crate::app::plugins::read(ctx)
        .ok()?
        .holds(leaving?)
        .cloned()
}

/// What is said of `going`, whose containers come off.
pub(super) fn noted(going: &Installed) -> Noted {
    Noted {
        target: going.plugin.clone(),
        because: format!(
            "its containers come off the machine, since the secret made for them goes back; {} \
             plugin remove {} takes the rest of it away",
            crate::PRODUCT,
            going.plugin
        ),
    }
}

/// Take `going`'s containers off for putting back `at`, saying so first; whether none is left.
pub(super) async fn off(
    ctx: &Ctx,
    going: &Installed,
    (at, stack): (&str, &std::path::Path),
) -> bool {
    ctx.narrator
        .say(&format!(
            "putting back {at} takes the containers of {} off the machine",
            going.plugin
        ))
        .await;
    containers_off(ctx, going, stack).await
}

/// `reversal`, once each file of `going` still there holds nothing that went back, naming
/// `going` where its containers were not taken `off`.
///
/// # Errors
///
/// Where one of its files cannot be written.
pub(super) fn without(
    ctx: &Ctx,
    going: &Installed,
    off: bool,
    mut reversal: Reversal,
) -> Result<Reversal, Box<Problem>> {
    crate::settings::files::kept_by(ctx, &going.plugin)?;
    if off {
        reversal.noted.push(noted(going));
    } else {
        reversal.left.push(still_running(&going.plugin));
    }
    Ok(reversal)
}
