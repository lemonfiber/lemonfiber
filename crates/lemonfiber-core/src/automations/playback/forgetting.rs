//! The viewing history kept per member, deleted on the operator's yes, each day's totals kept.

use super::record::{self, Day, Play, Recorded};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::{Forgetting, HistoryForgetting};

/// Delete the member and the item of every play kept, and of the play recorded last, where
/// `confirm` is given and this is no rehearsal; otherwise count the plays it would.
///
/// # Errors
///
/// Where the record cannot be held, read or written.
pub(super) fn forgotten(ctx: &Ctx, confirm: bool) -> Result<HistoryForgetting, Box<Problem>> {
    let deletes = confirm && !ctx.dry_run;
    let _held = deletes.then(|| record::held(ctx)).transpose()?;
    let mut plays = 0;
    for on in record::days(ctx) {
        let day = record::day(ctx, on)?;
        let members = day.plays.values().filter(|play| play.is_members()).count();
        plays += u64::try_from(members).unwrap_or(u64::MAX);
        if deletes && members > 0 {
            let plays = day
                .plays
                .into_iter()
                .map(|(key, play)| (key, Play::unnamed(play)))
                .collect();
            record::keep_day(ctx, on, &Day { plays, ..day })?;
        }
    }
    if deletes {
        let mut recorder = record::recorder(ctx)?;
        recorder.recorded = recorder.recorded.map(Recorded::unnamed);
        record::keep_recorder(ctx, &recorder)?;
    }
    Ok(HistoryForgetting {
        state: if deletes {
            Forgetting::Done
        } else {
            Forgetting::Unconfirmed
        },
        plays,
    })
}
