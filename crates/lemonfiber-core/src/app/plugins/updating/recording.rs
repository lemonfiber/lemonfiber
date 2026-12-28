//! Recording an update that held: the new version in place of the one it replaced.

use futures_util::future::BoxFuture;

use super::swapping::{Came, Coming};
use crate::app::Ctx;
use crate::plugin::{Installed, Register, Update};

/// Record the new version in place of the one it replaced, and put the front door in
/// step with what the update wrote and withdrew. Answers the record as it stands
/// after, or the update stopped by why it could not be written.
pub(super) async fn recorded(
    ctx: &Ctx,
    held: &Register,
    was: &Installed,
    coming: &Coming<'_>,
    account: &mut Update,
) -> Result<Register, Came> {
    let would = coming.would;
    let mut after = held.clone();
    after.forget(&was.plugin);
    let _ = after.record(would.clone());
    super::super::kept::kept(ctx, would, coming.source);
    super::super::aside::journalled(ctx, coming.aside)?;
    super::super::granting::journalled(
        ctx,
        &would.plugin,
        &was.granted,
        &would.granted,
        coming.stamp,
    )?;
    super::super::super::record::keep(super::super::kept_at(ctx).as_deref(), &after).map_err(
        |why| {
            Came::Stopped(format!(
                "the record of what is installed could not be written: {}",
                why.meaning
            ))
        },
    )?;
    account.install.recorded = true;
    crate::settings::before::discarded(ctx, would);
    if let Some(returning) = coming.returning {
        crate::seed::run::owning::carried_back(ctx, (was, would), &returning.aside.claimed);
    } else {
        let opened = crate::seed::run::owning::read_open(would, &account.install.proofs);
        crate::seed::run::owning::carried(ctx, (was, would), &opened);
    }
    account.install.ended = super::super::granting::unkept(was, &would.granted);
    let (lapsed, _) = super::super::granting::ending_now(
        ctx,
        coming.stack_manifest,
        held.installed(),
        after.installed(),
    );
    let (lapsed, _) = super::super::granting::ended(ctx, &mut after, &lapsed, coming.stamp).await?;
    account.install.ended.extend(lapsed);
    brought_in(ctx, was, would).await;
    super::super::aside::held(ctx, coming.aside);
    account.install.awaits =
        super::super::proving::waiting(ctx, coming.stack_manifest, would, coming.stack).await;
    Ok(after)
}

/// Bring what lemonfiber runs and shows for a plugin in step with `would`, recorded in place
/// of `was`: its scheduled runs, what was kept against it, and the routes and monitors of
/// what is installed.
pub(in crate::app::plugins) fn brought_in<'a>(
    ctx: &'a Ctx,
    was: &'a Installed,
    would: &'a Installed,
) -> BoxFuture<'a, ()> {
    use crate::app::{hosting, scheduled};
    Box::pin(async move {
        hosting::runs_withdrawn(ctx, &crate::scheduled::dropped(was, would)).await;
        hosting::runs_placed(ctx, std::slice::from_ref(would)).await;
        scheduled::owe(ctx, std::slice::from_ref(would), None);
        let _ = super::super::conformance::cleared(ctx, &would.plugin);
        crate::seed::run::reinstalled(ctx).await;
    })
}
