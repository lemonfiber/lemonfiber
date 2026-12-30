//! Recording an update that held: the new version in place of the one it replaced.

use super::{Came, Coming};
use crate::app::Ctx;
use crate::plugin::{Installed, Register, Update};
use crate::seed::run::Followed;

/// Record the new version in place of the one it replaced, and put the front door in
/// step with what the update wrote and withdrew. Answers the record as it stands after with
/// what the steps after it came to, or the update stopped by why it could not
/// be written.
pub(super) async fn recorded(
    ctx: &Ctx,
    held: &Register,
    was: &Installed,
    coming: &Coming<'_>,
    account: &mut Update,
) -> Result<(Register, Followed), Came> {
    let would = coming.would;
    let mut after = held.clone();
    after.replace(would.clone());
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
    let mut unsettled = super::super::uncoded::stopped(ctx, would, &account.install.proofs).await;
    let opened = crate::seed::run::owning::read_open(would, &account.install.proofs);
    crate::seed::run::owning::carried(ctx, (was, would), &opened);
    account.install.ended = super::super::granting::unkept(was, &would.granted);
    let (lapsed, _) = super::super::granting::ending_now(
        ctx,
        coming.stack_manifest,
        held.installed(),
        after.installed(),
    );
    let (lapsed, _) = super::super::granting::ended(ctx, &mut after, &lapsed, coming.stamp).await?;
    account.install.ended.extend(lapsed);
    super::super::super::hosting::runs_withdrawn(ctx, &crate::scheduled::dropped(was, would)).await;
    super::super::super::hosting::runs_placed(ctx, std::slice::from_ref(would)).await;
    super::super::super::scheduled::owe(ctx, std::slice::from_ref(would), None);
    super::super::kept::kept(ctx, would, coming.source);
    let _ = super::super::conformance::cleared(ctx, &would.plugin);
    let mut followed = crate::seed::run::reinstalled(ctx).await;
    unsettled.append(&mut followed.unsettled);
    account.install.awaits =
        super::super::proving::waiting(ctx, coming.stack_manifest, would, coming.stack).await;
    let own = |one: &crate::settings::run::Awaited| one.installed.plugin == would.plugin;
    unsettled.extend(super::super::uncoded::asked(ctx, &own).await);
    followed.unsettled = unsettled;
    Ok((after, followed))
}
