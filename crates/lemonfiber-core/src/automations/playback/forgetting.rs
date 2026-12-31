//! The viewing history kept per member, deleted on the operator's yes, each day's totals kept.

use std::path::PathBuf;

use lemonfiber_manifest::Date;

use super::record::{self, Play, Recorder};
use crate::app::recover::{journal_at, unwatched, unwatched_until, watched};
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
    let mut recorder = if deletes {
        begun(ctx)?
    } else {
        record::recorder(ctx)?
    };
    let gone = taken_out(ctx, deletes, None)?;
    doubted(ctx, &mut recorder, &gone);
    let there = record::days(ctx)?;
    let unsure = gone.unnamed.max(recorder.unsure_until(&there));
    let cleanup_from = super::super::cleanup::unplaceable_until(ctx, unsure);
    if !deletes {
        let cleaned = gone
            .journal
            .map_err(|failure| Box::new(failure.problem()))?;
        return Ok(HistoryForgetting {
            state: Forgetting::Unconfirmed,
            plays: gone.plays,
            cleaned,
            cleanup_from,
        });
    }
    recorder.forgetting = false;
    record::keep_recorder(ctx, &recorder)?;
    gone.answered(cleanup_from)
}

/// Note that the history is deleted from here on, naming nothing any more and remembered until
/// it is finished. What the recorder keeps of itself is dropped where it cannot be read.
///
/// # Errors
///
/// Where what the recorder keeps can neither be read nor dropped, or cannot be written.
fn begun(ctx: &Ctx) -> Result<Recorder, Box<Problem>> {
    let mut recorder = match record::recorder(ctx) {
        Ok(recorder) => recorder,
        Err(unread) => {
            record::drop_recorder(ctx).map_err(|_| unread)?;
            let mut recorder = Recorder::default();
            recorder.doubted(ctx.stamp());
            recorder
        }
    };
    recorder.unname();
    recorder.deleted = Some(ctx.stamp());
    recorder.deletions += 1;
    recorder.forgetting = true;
    record::keep_recorder(ctx, &recorder)?;
    Ok(recorder)
}

/// Finish a deletion that was cut off, where one was: everything from before it goes, and
/// nothing recorded since. One that leaves something is tried again at the next wake.
///
/// # Errors
///
/// Where the record cannot be read, listed or written.
pub(super) fn finished(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let mut recorder = record::recorder(ctx)?;
    let Some(deleted) = recorder.deleted.filter(|_| recorder.forgetting) else {
        return Ok(());
    };
    let gone = taken_out(ctx, true, Some(deleted))?;
    doubted(ctx, &mut recorder, &gone);
    recorder.forgetting = gone.answered(None).is_err();
    record::keep_recorder(ctx, &recorder)
}

/// What a deletion took out, and what it could not.
struct Gone {
    /// How many plays kept under a member.
    plays: u64,
    /// The start of the last day on which a play that names no title was heard.
    unnamed: Option<Instant>,
    /// Each day that cannot be read.
    days: Vec<Date>,
    /// Each file beside the days that could not be removed.
    files: Vec<PathBuf>,
    /// Why what cleanup keeps could not be let go of, where it could not.
    plans: Option<Box<Problem>>,
    /// Of how many titles the change journal said when they were last played, or why that
    /// could not be read or taken out.
    journal: Result<u64, store::Failure>,
}

impl Gone {
    /// What the deletion answers, where library cleanup can draw a plan again `cleanup_from`.
    ///
    /// # Errors
    ///
    /// Where anything was left: each named, the first with the rest beneath it.
    fn answered(self, cleanup_from: Option<Instant>) -> Result<HistoryForgetting, Box<Problem>> {
        let mut left = Vec::new();
        if !self.days.is_empty() {
            left.push(still_kept(&self.days, self.plays, cleanup_from));
        }
        if !self.files.is_empty() {
            left.push(still_there(&self.files, self.plays));
        }
        left.extend(self.plans.map(|unforgotten| *unforgotten));
        let cleaned = match self.journal {
            Ok(cleaned) => cleaned,
            Err(failure) => {
                left.push(still_journalled(self.plays, &failure));
                0
            }
        };
        let refused = left
            .into_iter()
            .rev()
            .reduce(|beneath, one| one.caused_by(beneath));
        match refused {
            Some(refused) => Err(Box::new(refused)),
            None => Ok(HistoryForgetting {
                state: Forgetting::Done,
                plays: self.plays,
                cleaned,
                cleanup_from,
            }),
        }
    }
}

/// Take out every play kept under a member, or where a deletion made at `until` is finished
/// each from before it, with what else names what was played; only counted unless `deletes`.
///
/// # Errors
///
/// Where the days cannot be listed or one cannot be written.
fn taken_out(ctx: &Ctx, deletes: bool, until: Option<Instant>) -> Result<Gone, Box<Problem>> {
    let now = ctx.stamp();
    let goes = |play: &Play| until.is_none_or(|at| play.started <= at || play.started > now);
    let mut gone = Gone {
        plays: 0,
        unnamed: None,
        days: Vec::new(),
        files: Vec::new(),
        plans: None,
        journal: journalled(ctx, deletes, until),
    };
    if deletes {
        gone.plans = super::super::cleanup::forgotten(ctx, until).err();
        gone.files = record::cleared(ctx);
    }
    for on in record::days(ctx)? {
        let Ok(day) = record::day(ctx, on) else {
            gone.days.push(on);
            continue;
        };
        let (day, plays) = day.without(&goes);
        gone.plays += plays;
        gone.unnamed = gone.unnamed.max(day.unnamed);
        if deletes {
            record::keep_day(ctx, on, &day)?;
        }
    }
    Ok(gone)
}

/// Note what was played on each day `gone` left as not known.
fn doubted(ctx: &Ctx, recorder: &mut Recorder, gone: &Gone) {
    for on in &gone.days {
        let heard = recorder.last_heard_on(*on);
        recorder.doubted(heard.unwrap_or_else(|| ctx.stamp()));
    }
}

/// The refusal of a deletion that `deleted` so many plays and left the files `left`.
fn still_there(left: &[PathBuf], deleted: u64) -> Problem {
    let files: Vec<String> = left.iter().map(|one| one.display().to_string()).collect();
    let files = files.join(", ");
    Problem::new(
        HISTORY_LEFT,
        format!("Part of the viewing history could not be deleted: {files}"),
        format!(
            "Plays deleted for good: {deleted}. Each file named was put aside because it could \
             not be read, or left by a write that was cut off, and may still say what members \
             watched."
        ),
        Remedy::new("Remove each file named, then delete the history again")
            .with_detail("lemonfiber playback-stats forget --confirm"),
    )
}

/// How many titles the change journal says were played before cleanup deleted them, taken
/// out of it where `deletes`.
///
/// # Errors
///
/// Where the journal cannot be read or written.
fn journalled(ctx: &Ctx, deletes: bool, until: Option<Instant>) -> Result<u64, store::Failure> {
    let Some(paths) = crate::app::targets::layout(ctx) else {
        return Ok(0);
    };
    match until {
        _ if !deletes => journal_at(&paths.journal()).map(|journal| watched(journal.changes())),
        None => unwatched(&paths.journal()),
        Some(until) => unwatched_until(&paths.journal(), until),
    }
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
