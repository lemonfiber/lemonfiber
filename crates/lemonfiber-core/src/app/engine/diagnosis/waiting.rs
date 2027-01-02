//! The checks over what waits on the operator, and over what a start left out meanwhile.

use std::sync::Arc;

use crate::app::Ctx;
use crate::doctor::Check;

/// What waits on the operator: each secret a service is held back for, and each credential
/// of theirs a third-party plugin's service waits to be granted, beside what the last start
/// left out.
pub(super) fn waiting_on_the_operator(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> [Box<dyn Check>; 3] {
    [
        Box::new(crate::doctor::waiting::WaitingCheck::new(Arc::new(
            crate::settings::run::HeldBack::of(ctx, manifest),
        ))),
        Box::new(crate::doctor::left_out::LeftOutCheck::new(
            ctx.clone(),
            Arc::new(crate::settings::run::HeldBack::of(ctx, manifest)),
        )),
        Box::new(crate::doctor::withheld::WithheldCheck::new(Arc::new(
            crate::app::plugins::granting::OperatorsWaiting::of(ctx, manifest),
        ))),
    ]
}
