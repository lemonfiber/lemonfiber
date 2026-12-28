//! The hourly wake that keeps what this machine learns only by looking: what the line
//! carried, and whether a newer lemonfiber is out.
//!
//! Every read the web API answers is a rehearsal, so a reading keeps none of it. This is
//! the run that does, on a beat its heartbeat holds it to, whether or not anybody is
//! looking — and the one that hands the download clients a spent cap's limits, and draws a
//! cleanup plan where the data location is nearly full.

use std::time::Duration;

use serde::Serialize;

use crate::bandwidth::Sharing;
use crate::model::UpdateReport;

use super::command::BandwidthAsked;
use super::ctx::Wakes;
use super::watcher::checking::checked_in;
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

/// Wake every `interval`, keeping what each look learns and checking in after it.
///
/// A rehearsal looks once and does not wait, because what it is asked is what a wake
/// would keep and not what will happen in an hour. Nothing else ends it.
pub(crate) async fn upkeep(ctx: &Ctx, interval: Duration) -> UpkeepReport {
    if ctx.dry_run {
        return woken(ctx).await;
    }
    let mut wakes = Wakes::of(ctx);
    loop {
        if let Some(now) = wakes.next().await {
            drop(woken(&now).await);
            checked_in(&now, UPKEEP).await;
        }
        tokio::time::sleep(interval).await;
    }
}

/// One look: the line read as a run that asked nothing reads it, and the update check.
async fn woken(ctx: &Ctx) -> UpkeepReport {
    let (line, unread) =
        match crate::bandwidth::run::bandwidth(ctx, &BandwidthAsked::default()).await {
            Ok(sharing) => (
                Some(Sharing {
                    rehearsed: ctx.dry_run,
                    ..sharing
                }),
                None,
            ),
            Err(problem) => (None, Some(problem.summary)),
        };
    crate::automations::cleanup_pressed(ctx).await;
    UpkeepReport {
        line,
        unread,
        update: crate::self_update::run::standing(ctx, None).await,
        rehearsed: ctx.dry_run,
    }
}
