//! Recording an update that held: the new version in place of the one it replaced.

use futures_util::future::BoxFuture;

use super::swapping::{Came, Coming};
use crate::app::Ctx;
use crate::credential::Ended;
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::Unsettled;
use crate::plugin::{Installed, Register, Update};

/// Record the new version in place of the one it replaced, and put the front door in
/// step with what the update wrote and withdrew. Answers the record as it stands after with
/// each step after it that did not come through, or the update stopped by why it could not
/// be written.
pub(super) async fn recorded(
    ctx: &Ctx,
    held: &Register,
    was: &Installed,
    coming: &Coming<'_>,
    account: &mut Update,
) -> Result<(Register, Vec<Unsettled>), Came> {
    let would = coming.would;
    let mut after = held.clone();
    after.replace(would.clone());
    super::super::kept::kept(ctx, would, coming.source);
    let (ended, given) = (&was.granted, &would.granted);
    super::super::granting::journalled(ctx, &would.plugin, ended, given, coming.stamp)?;
    super::super::granting::keys::dropped(ctx, was, Some(would))?;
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
    let run = (coming.stack_manifest, coming.stamp);
    let Finished { lapsed, unsettled } =
        finished(ctx, (was, would), (held, &mut after), run).await?;
    account.install.ended.extend(lapsed);
    super::super::aside::journalled(ctx, coming.aside)?;
    super::super::aside::held(ctx, coming.aside);
    account.install.awaits =
        super::super::proving::waiting(ctx, coming.stack_manifest, would, coming.stack).await;
    Ok((after, unsettled))
}

/// What finishing an update came to.
pub(in crate::app::plugins) struct Finished {
    /// Each grant it ended.
    pub(in crate::app::plugins) lapsed: Vec<Ended>,
    /// Each step after it that did not come through.
    pub(in crate::app::plugins) unsettled: Vec<Unsettled>,
}

/// Finish the update of `was` to `would` once the record holds it: end each grant lapsing
/// between the record `before` and the one `after`, against the stack's manifest and
/// journalled under `run`'s stamp, and bring what lemonfiber runs and shows for the plugin in
/// step, its scheduled runs, what was kept against it, and the routes and monitors of what is
/// installed.
///
/// # Errors
///
/// Where a grant could not be ended.
pub(in crate::app::plugins) fn finished<'a>(
    ctx: &'a Ctx,
    (was, would): (&'a Installed, &'a Installed),
    (before, after): (&'a Register, &'a mut Register),
    (manifest, stamp): (&'a lemonfiber_manifest::Manifest, Instant),
) -> BoxFuture<'a, Result<Finished, Box<Problem>>> {
    use super::super::granting::{ended, ending_now};
    use crate::app::{hosting, scheduled};
    Box::pin(async move {
        let (lapsed, _) = ending_now(ctx, manifest, before.installed(), after.installed());
        let (lapsed, _) = ended(ctx, after, &lapsed, stamp).await?;
        hosting::runs_withdrawn(ctx, &crate::scheduled::dropped(was, would)).await;
        hosting::runs_placed(ctx, std::slice::from_ref(would)).await;
        scheduled::owe(ctx, std::slice::from_ref(would), None);
        let _ = super::super::conformance::cleared(ctx, &would.plugin);
        let unsettled = crate::seed::run::reinstalled(ctx).await;
        Ok(Finished { lapsed, unsettled })
    })
}
