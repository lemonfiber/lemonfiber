//! The hourly wake that keeps what this machine learns only by looking: what the line
//! carried, and whether a newer lemonfiber is out.
//!
//! Every read the web API answers is a rehearsal, so a reading keeps none of it. This is
//! the run that does, on a beat its heartbeat holds it to, whether or not anybody is
//! looking — and the one that hands the download clients a spent cap's limits, draws a
//! cleanup plan where the data location is nearly full, hands the announce watcher the filters
//! lemonfiber keeps, and tests again each automation whose
//! test did not hold.

use std::time::Duration;

use serde::Serialize;

use crate::bandwidth::Sharing;
use crate::model::UpdateReport;

use super::command::BandwidthAsked;
use super::ctx::Wakes;
use super::hosting::waking::reason;
use super::watcher::covering::UPKEEP;
use super::Ctx;

/// How long the wake sleeps between looks: the beat its heartbeat expects.
pub(crate) const WAKING: Duration = Duration::from_secs(UPKEEP.every_s);

/// What one wake came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct UpkeepReport {
    /// What the line carried and how it is shared, where it could be read.
    pub line: Option<Sharing>,
    /// Why the line could not be read, where it could not.
    pub unread: Option<String>,
    /// Where this copy of lemonfiber stands against the newest one known.
    pub update: UpdateReport,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

/// Wake every `interval`, keeping what each look learns and checking in after one that
/// learned it.
///
/// A rehearsal looks once and does not wait, because what it is asked is what a wake
/// would keep and not what will happen in an hour. Nothing else ends it.
pub(crate) async fn upkeep(ctx: &Ctx, interval: Duration) -> UpkeepReport {
    if ctx.dry_run {
        return woken(ctx).await.0;
    }
    let mut wakes = Wakes::of(ctx, UPKEEP).await;
    loop {
        if let Some(now) = wakes.next().await {
            let (_, why) = woken(&now).await;
            wakes.came_to(&now, why).await;
        }
        tokio::time::sleep(interval).await;
    }
}

/// One look: the line read as a run that asked nothing reads it, and the update check. With
/// it, why it came to nothing where the line could not be read.
async fn woken(ctx: &Ctx) -> (UpkeepReport, Option<&'static str>) {
    let (line, unread, why) =
        match crate::bandwidth::run::bandwidth(ctx, &BandwidthAsked::default()).await {
            Ok(sharing) => (
                Some(Sharing {
                    rehearsed: ctx.dry_run,
                    ..sharing
                }),
                None,
                None,
            ),
            Err(problem) => {
                let why = reason(&problem);
                (None, Some(problem.summary), Some(why))
            }
        };
    crate::automations::cleanup_pressed(ctx).await;
    Box::pin(crate::automations::filters_rehanded(ctx)).await;
    Box::pin(crate::automations::tested(ctx, true)).await;
    let report = UpkeepReport {
        line,
        unread,
        update: crate::self_update::run::standing(ctx, None).await,
        rehearsed: ctx.dry_run,
    };
    (report, why)
}
