//! What a diagnosis says of what waits on the operator.

use std::sync::Arc;

use super::Stack;
use crate::app::Ctx;
use crate::doctor::Check;

/// What waits on the operator: each service to be let reach the core from behind its fence, each
/// secret a service is held back for, and each credential of theirs a third-party plugin's
/// service waits to be granted.
pub(super) fn waiting_on_the_operator(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> [Box<dyn Check>; 3] {
    [
        Box::new(crate::doctor::reaching::ReachingCheck::new(Arc::new(
            crate::app::plugins::granting::reaching::standing::ReadHere::of(ctx, manifest),
        ))),
        Box::new(crate::doctor::waiting::WaitingCheck::new(Arc::new(
            crate::settings::run::HeldBack::of(ctx, manifest),
        ))),
        Box::new(crate::doctor::withheld::WithheldCheck::new(Arc::new(
            crate::app::plugins::granting::OperatorsWaiting::of(ctx, manifest),
        ))),
    ]
}

/// Each installed service handed the listener's address that its fence, where it has one, may let
/// through: one the operator does not let reach the core is named by a check of its own.
pub(super) fn let_reach(ctx: &Ctx, stack: &Stack) -> Vec<String> {
    let held_off: Vec<String> =
        crate::app::plugins::granting::reaching::every(ctx, &stack.manifest, &stack.installed)
            .into_iter()
            .filter(|one| !one.granted)
            .filter_map(|one| one.grant.reaching().map(str::to_owned))
            .collect();
    let mut given = crate::listener::reaching(&stack.installed);
    given.retain(|service| !held_off.contains(service));
    given
}
