//! What changing the apps or the authenticator models a device key may come from tells
//! the operator, and revokes.

use crate::app::Ctx;
use crate::error::Problem;

use super::super::{authenticator, identity, AppIdentity};
use super::heard;
use super::swept;

/// Tell the operator of every maker `setting`, the one naming the operator's own builds
/// or the one naming the trusted authenticator models, gained or lost in going from `was`
/// to `now`, then revoke every device key a maker no longer trusted made, as changing the
/// setting asks.
///
/// # Errors
///
/// A [`Problem`] where the record cannot be read, swept or written.
pub async fn makers_changed(
    ctx: &Ctx,
    setting: &str,
    was: Option<&str>,
    now: Option<&str>,
) -> Result<(), Box<Problem>> {
    let named = |value: Option<&str>| {
        value
            .map(|value| makers(setting, value))
            .unwrap_or_default()
    };
    let (before, after) = (named(was), named(now));
    for added in after.iter().filter(|maker| !before.contains(maker)) {
        heard::app(ctx, setting, added, true).await;
    }
    for removed in before.iter().filter(|maker| !after.contains(maker)) {
        heard::app(ctx, setting, removed, false).await;
    }
    swept(ctx).await
}

/// Every maker `value` of `setting` names, as a device key records what made it.
fn makers(setting: &str, value: &str) -> Vec<String> {
    if setting == authenticator::SETTING {
        return authenticator::read_all(value)
            .0
            .iter()
            .map(|model| authenticator::maker(model))
            .collect();
    }
    identity::read_all(value)
        .0
        .iter()
        .map(AppIdentity::written)
        .collect()
}
