//! The checks of what waits on the operator.

use std::sync::Arc;

use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::doctor::Check;

/// What waits on the operator: each secret a service is held back for, and each credential
/// of theirs a third-party plugin's service waits to be granted, and each setting to be given
/// again because it cannot be read.
pub(super) fn waiting_on_the_operator(ctx: &Ctx, manifest: &Manifest) -> [Box<dyn Check>; 3] {
    [
        Box::new(crate::doctor::unread_settings::UnreadSettingsCheck::new(
            ctx.clone(),
        )),
        Box::new(crate::doctor::waiting::WaitingCheck::new(Arc::new(
            crate::settings::run::HeldBack::of(ctx, manifest),
        ))),
        Box::new(crate::doctor::withheld::WithheldCheck::new(Arc::new(
            crate::app::plugins::granting::OperatorsWaiting::of(ctx, manifest),
        ))),
    ]
}
