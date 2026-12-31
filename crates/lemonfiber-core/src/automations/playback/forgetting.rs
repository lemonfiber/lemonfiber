//! The viewing history kept per member, deleted on the operator's yes, each day's totals kept.

use lemonfiber_manifest::Date;

use super::record;
use crate::app::recover::{journal_at, unwatched, watched};
use crate::app::Ctx;
use crate::config::store;
use crate::error::codes::automation::HISTORY_LEFT;
use crate::error::{Diagnose as _, Problem, Remedy};
use crate::instant::Instant;
use crate::model::{Forgetting, HistoryForgetting};

/// Delete every play kept under a member, what names the play recorded last, what cleanup
/// drew from them, and what the change journal says of when a title it deleted was played,
/// where `confirm` is given and this is no rehearsal; otherwise count what it would. A play
/// going on counts as deleted, and is kept under nobody until it ends.
///
/// Neither a day that cannot be read nor a journal that cannot be rewritten keeps the rest
/// from being deleted.
///
/// # Errors
///
/// Where the record cannot be held, listed, read or written, a day of it was left because
/// it cannot be read, or what the change journal says stays in it.
pub(super) fn forgotten(ctx: &Ctx, confirm: bool) -> Result<HistoryForgetting, Box<Problem>> {
    let deletes = confirm && !ctx.dry_run;
    let _held = deletes.then(|| record::held(ctx)).transpose()?;
    let mut recorder = record::recorder(ctx)?;
    if deletes {
        recorder.unname();
        recorder.deleted = Some(ctx.stamp());
        record::keep_recorder(ctx, &recorder)?;
        super::super::cleanup::forgotten(ctx)?;
    }
    let journal = journalled(ctx, deletes);
    let mut plays = 0;
    let mut unnamed = recorder.unread;
    let mut left = Vec::new();
    for on in record::days(ctx)? {
        let Ok(day) = record::day(ctx, on) else {
            left.push(on);
            continue;
        };
        plays += u64::try_from(day.plays.len()).unwrap_or(u64::MAX);
        let day = day.forgotten();
        unnamed = unnamed.max(day.unnamed);
        if deletes {
            record::keep_day(ctx, on, &day)?;
        }
    }
    let unread = left.iter().filter_map(|on| starting(*on)).max();
    let cleanup_from = super::super::cleanup::unplaceable_until(ctx, unnamed.max(unread));
    if deletes && !left.is_empty() {
        recorder.unread = recorder.unread.max(unread);
        record::keep_recorder(ctx, &recorder)?;
        let left = still_kept(&left, plays, cleanup_from);
        return Err(Box::new(match &journal {
            Ok(_) => left,
            Err(failure) => left.caused_by(still_journalled(plays, failure)),
        }));
    }
    let cleaned = journal.map_err(|failure| {
        Box::new(if deletes {
            still_journalled(plays, &failure)
        } else {
            failure.problem()
        })
    })?;
    Ok(HistoryForgetting {
        state: if deletes {
            Forgetting::Done
        } else {
            Forgetting::Unconfirmed
        },
        plays,
        cleaned,
        cleanup_from,
    })
}

/// How many titles the change journal says were played before cleanup deleted them, taken
/// out of it where `deletes`.
///
/// # Errors
///
/// Where the journal cannot be read or written.
fn journalled(ctx: &Ctx, deletes: bool) -> Result<u64, store::Failure> {
    let Some(paths) = crate::app::targets::layout(ctx) else {
        return Ok(0);
    };
    if deletes {
        return unwatched(&paths.journal());
    }
    journal_at(&paths.journal()).map(|journal| watched(journal.changes()))
}

/// The refusal of a deletion that `deleted` so many plays and left what the change journal
/// says.
fn still_journalled(deleted: u64, failure: &store::Failure) -> Problem {
    Problem::new(
        HISTORY_LEFT,
        "When titles library cleanup deleted were last played may still be in the change journal",
        format!(
            "Plays deleted for good: {deleted}. The change journal could not be read or \
             written, so for each title library cleanup deleted it may still say when it was \
             last played and how many plays were finished, naming nobody."
        ),
        Remedy::new("Put right what kept the change journal, then delete the history again")
            .with_detail("lemonfiber playback-stats forget --confirm"),
    )
    .caused_by(failure.problem())
}

/// When the day `on` starts.
fn starting(on: Date) -> Option<Instant> {
    Instant::from_service_text(&format!("{on}T00:00:00Z"))
}

/// The refusal of a deletion that `deleted` so many plays and left the days `left`, with when
/// library cleanup can draw a plan again.
fn still_kept(left: &[Date], deleted: u64, cleanup_from: Option<Instant>) -> Problem {
    let days: Vec<String> = left.iter().map(ToString::to_string).collect();
    let days = days.join(", ");
    let cleanup = cleanup_from.map_or_else(String::new, |from| {
        format!(", and none before {}", from.said())
    });
    Problem::new(
        HISTORY_LEFT,
        format!("The viewing history of {days} could not be read, so it was not deleted"),
        format!(
            "Every other day's was deleted for good: {deleted} plays. What members watched on \
             {days} may still be kept. Library cleanup draws no plan while they cannot be \
             read{cleanup}."
        ),
        Remedy::new("Remove the file of each day named, then delete the history again")
            .with_detail("lemonfiber playback-stats forget --confirm"),
    )
}
