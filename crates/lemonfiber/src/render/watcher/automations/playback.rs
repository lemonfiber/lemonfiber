//! Playback statistics, as `lemonfiber playback-stats` says them.

use lemonfiber_core::model::{
    Forgetting, HistoryDeletion, HistoryForgetting, PlaybackReporting, PlaybackState,
    PlaybackStatsReport,
};

use super::proved_by;
use crate::render::Lines;

/// What the statistics' proof is called where its lines say it.
const PROOF: &str = "Its proof";

/// Seconds in an hour.
const HOUR: u64 = 3600;

/// Playback statistics: where they stand, their proof, whether the recorder is hosted, the
/// backfill, the days kept and each day's totals.
pub(super) fn playback_stats(report: &PlaybackStatsReport) -> Lines {
    let mut lines = Lines::default();
    if report.rehearsed {
        lines.put("Rehearsal: nothing was asked of the recorder or kept.");
    }
    if let Some(forgetting) = &report.forgetting {
        lines.put(forgotten(forgetting));
    }
    lines.put(format!("Playback statistics are {}.", state(report.state)));
    if report.state == PlaybackState::Unconfigured {
        return lines;
    }
    proved_by(&mut lines, PROOF, &report.proof);
    if !report.hosted {
        lines.put("The recorder is not hosted, so nothing is recorded: run `lemonfiber hosting install playback`.");
    }
    match report.last_heard {
        Some(at) => lines.put(format!("A session was last heard {}.", at.said())),
        None => lines.put("No session has been heard yet."),
    }
    if report.stale {
        lines.put("The media server does not answer, so these figures are the last known.");
    }
    if let Some(why) = &report.history_unread {
        lines.put(format!(
            "Members' viewing history counts as off, since whether it is on cannot be read: {why}"
        ));
    }
    if let Some(at) = report.deleted {
        lines.put(format!(
            "The viewing history was last deleted {}.",
            at.said()
        ));
    }
    if report.deletion == Some(HistoryDeletion::CutOff) {
        lines.put("That deletion was cut off: the recorder finishes it at its next wake, and `lemonfiber playback-stats forget --confirm` does it now.");
    }
    let backfill = &report.backfill;
    lines.put(match backfill.reporting {
        PlaybackReporting::Kept if backfill.done => {
            "The backfill has reached the newest play the media server reports.".to_owned()
        }
        PlaybackReporting::Kept => backfill.reached.map_or_else(
            || "The backfill has not taken a page yet.".to_owned(),
            |reached| format!("The backfill has come to {}.", reached.said()),
        ),
        PlaybackReporting::NotKept => {
            "The media server keeps no playback reporting, so what was played while the recorder did not listen is not held.".to_owned()
        }
        PlaybackReporting::Unasked => "The media server has not been asked for its playback reporting yet.".to_owned(),
    });
    if backfill.asked {
        lines.put("A backfill is asked for at the recorder's next wake.");
    }
    if let Some(horizon) = backfill.horizon {
        lines.put(format!("The record begins {}.", horizon.said()));
    }
    lines.put(format!("Days kept: {}.", report.keep_days));
    for day in &report.days {
        lines.put(format!(
            "  {}: {} plays, {}",
            day.day,
            day.plays,
            hours(day.seconds)
        ));
    }
    lines
}

/// What deleting the viewing history kept per member came to, in words.
fn forgotten(forgetting: &HistoryForgetting) -> String {
    let cleanup = forgetting.cleanup_from.map_or_else(String::new, |from| {
        format!(
            " Once they are gone, library cleanup draws no plan before {}.",
            from.said()
        )
    });
    let said = match forgetting.state {
        Forgetting::Unconfirmed => format!(
            "Plays kept under a member: {}. Nothing was deleted. Deleting them cannot be undone, and each day's totals stay: `lemonfiber playback-stats forget --confirm`.",
            forgetting.plays
        ),
        Forgetting::Done => format!(
            "Deleted for good, plays kept under a member: {}. Each day's totals stay.",
            forgetting.plays
        ),
    };
    format!(
        "{said} {} What the media server keeps of its own is not touched.{cleanup}",
        journalled(forgetting)
    )
}

/// What becomes of what the change journal says of titles cleanup deleted, in words.
fn journalled(forgetting: &HistoryForgetting) -> String {
    let goes = match forgetting.state {
        Forgetting::Unconfirmed => "would go",
        Forgetting::Done => "went",
    };
    format!(
        "Titles library cleanup deleted of which the change journal said when they were last played: {}. That {goes} too; the title, its path and the rule that chose it stay, as the record of what lemonfiber deleted.",
        forgetting.cleaned
    )
}

/// Where the statistics stand, in words.
const fn state(state: PlaybackState) -> &'static str {
    match state {
        PlaybackState::Unconfigured => {
            "not run: no media server in this stack declares playback reporting"
        }
        PlaybackState::Verifying => "being verified",
        PlaybackState::Ingesting => "recording",
        PlaybackState::Backfilled => "recording, backfilled",
        PlaybackState::ForwardOnly => "recording from the recorder's first wake on",
        PlaybackState::Degraded => "degraded",
    }
}

/// Seconds watched, as whole hours and minutes.
fn hours(seconds: u64) -> String {
    format!("{}h {:02}m", seconds / HOUR, seconds % HOUR / 60)
}
