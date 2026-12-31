//! The quality choice, what it costs, and what became of applying it.
//!
//! One of the renderers, its own file so each answer's shape is read on its own.
//! Every one of them builds lines and hands them back; the printer is at the edge.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{
    Disposition, MusicChoice, MusicReport, PresetChoice, ProfileLimit, QualityReport, QualitySync,
    ScoreExplained, ScoreStanding, SyncApplied, SyncDiff, SyncState, Total, Triggered,
    UpgradeReport,
};
use lemonfiber_core::PRODUCT;
use lemonfiber_words::bytes::humanize;

use super::Lines;

/// What became of a choice, then what it changes where the stack said.
fn saved(became: &str, changes: Option<&str>) -> String {
    changes.map_or_else(
        || became.to_owned(),
        |changes| format!("{became} {changes}"),
    )
}

/// The quality choice, what each preset means, and what the command did with it.
pub(super) fn quality(report: &QualityReport) -> Lines {
    let mut lines = Lines::default();
    for choice in &report.choices {
        lines.extend(preset_choice(choice));
    }
    if let Some(choice) = &report.music {
        lines.extend(music_choice(choice));
    }
    match report.disposition {
        // A change is forward-looking, and this is where the operator is told so —
        // the expectation is often the opposite, that lowering quality shrinks the
        // library or raising it re-grabs everything.
        Disposition::Recorded => {
            lines.spaced(saved("Saved.", report.changes.as_deref()));
            if report.customised {
                lines.put(format!(
                    "Your quality sync config is customised, so this preset will not apply on its \
                     own. Run `{PRODUCT} quality reapply` to let it overwrite your edits."
                ));
            }
        }
        Disposition::Rehearsed => {
            lines.spaced(saved("Would save.", report.changes.as_deref()));
        }
        Disposition::Unchanged => {
            lines.spaced("Already chosen — nothing saved.");
        }
        Disposition::Pending => {
            if let Some(choice) = &report.proposed {
                lines.extend(preset_choice(choice));
            }
            lines.spaced(
                "Not saved: this machine would have to transcode this in software, which will not \
                 play well. Re-run with --confirm to choose it anyway, or run the media server \
                 natively.",
            );
        }
        // Re-asserting the preset over the config: say whether it overwrote an edit.
        Disposition::Reapplied => {
            if report.customised {
                lines.spaced(
                    "Reapplied the preset, overwriting your customised quality sync config.",
                );
            } else {
                lines.spaced("Reapplied the preset. The quality sync config was already in step.");
            }
        }
        // A rehearsed reapply: preview whether it would overwrite an edit.
        Disposition::WouldReapply => {
            if report.customised {
                lines.spaced(
                    "Would reapply the preset, overwriting your customised quality sync config.",
                );
            } else {
                lines.spaced(
                    "Would reapply the preset. The quality sync config is already in step.",
                );
            }
        }
        Disposition::Synced => {
            lines
                .spaced("Synced: each curator's changes were recorded in the journal and written.");
        }
        Disposition::WouldSync => {
            lines.spaced(
                "Would sync: each curator's changes are listed below, and nothing was written.",
            );
        }
        // A plain show reports the state; a customised config is worth naming.
        Disposition::Shown => {
            if report.customised {
                lines.spaced(format!(
                    "Your quality sync config is customised — the preset is no longer \
                     authoritative. Run `{PRODUCT} quality reapply` to re-assert it over your \
                     edits."
                ));
            }
        }
    }
    // After the sentence, never instead of it, and for both reapplies: consent to an
    // overwrite is consent to something the operator was shown, and a rehearsal is
    // where they are shown it while it is still a question. Empty everywhere else,
    // because nothing but a reapply carries an edit to report.
    lines.extend(replaced(report));
    for synced in &report.sync {
        lines.extend(sync_line(synced));
    }
    if let Some(explained) = &report.explained {
        lines.extend(explained_lines(explained));
    }
    lines
}

/// A release's score: each format it matches with what the profile gives it, the total,
/// and how that stands against the profile's minimum and cutoff.
fn explained_lines(explained: &ScoreExplained) -> Lines {
    let mut lines = Lines::default();
    let by = explained.curator.as_deref().unwrap_or("no curator");
    lines.spaced(format!(
        "{} ({}), as {by} scores it:",
        explained.release, explained.media_type
    ));
    for one in &explained.formats {
        lines.put(format!("  {:+} {}", one.score, one.format));
    }
    let standing = match (explained.standing, explained.minimum, explained.cutoff) {
        (ScoreStanding::BelowMinimum, Some(minimum), _) => {
            format!("below the minimum of {minimum}, so it is not taken")
        }
        (ScoreStanding::Taken, Some(minimum), Some(cutoff)) => format!(
            "at or past the minimum of {minimum} and short of the cutoff of {cutoff}, so it \
             is taken and a better release still replaces it"
        ),
        (ScoreStanding::AtCutoff, _, Some(cutoff)) => {
            format!("at or past the cutoff of {cutoff}, so it is taken and kept")
        }
        (ScoreStanding::Unprofiled, _, _) => {
            "not scored: the curator parses it as nothing it holds".to_owned()
        }
        _ => "not known".to_owned(),
    };
    let profile = explained
        .profile
        .as_deref()
        .map_or_else(String::new, |profile| format!(" under {profile}"));
    lines.put(format!("  total {}{profile}: {standing}.", explained.total));
    if let Some(why) = &explained.why {
        lines.put(format!("  {why}"));
    }
    lines
}

/// What a diff creates, changes and removes, one line each.
fn diff_lines(diff: &SyncDiff) -> Lines {
    let mut lines = Lines::default();
    for format in &diff.formats_created {
        lines.put(format!("  + custom format {format}"));
    }
    for profile in &diff.profiles_created {
        lines.put(format!("  + quality profile {profile}"));
    }
    for change in &diff.scores_changed {
        let from = change
            .from
            .map_or_else(|| "no score".to_owned(), |from| from.to_string());
        lines.put(format!(
            "  ~ {} gives {} {} (was {from})",
            change.profile, change.format, change.to
        ));
    }
    for change in &diff.limits_changed {
        let limit = match change.limit {
            ProfileLimit::Minimum => "minimum score",
            ProfileLimit::Cutoff => "cutoff score",
        };
        lines.put(format!(
            "  ~ {} {limit} {} (was {})",
            change.profile, change.to, change.from
        ));
    }
    for format in &diff.formats_removed {
        lines.put(format!("  - custom format {format}"));
    }
    lines
}

/// What a sync asked of lemonfiber did with one curator.
fn applied_line(applied: &SyncApplied) -> String {
    match applied {
        SyncApplied::Written => {
            "Recorded and written; the quality sync takes it up when it next runs.".to_owned()
        }
        SyncApplied::Rehearsed => "Nothing written: this was a rehearsal.".to_owned(),
        SyncApplied::Unchanged => "Nothing to write.".to_owned(),
        SyncApplied::Kept { path } => format!(
            "Nothing written: your edit to {path} stands. Run `{PRODUCT} quality reapply` to \
             put the preset back over it."
        ),
        SyncApplied::Refused { why } => format!("Not written: {why}"),
    }
}

/// Where the quality sync stands with one curator, and why where it is not in step.
fn sync_line(synced: &QualitySync) -> Lines {
    let mut lines = Lines::default();
    let standing = match synced.state {
        SyncState::Unconfigured => "cannot be proved",
        SyncState::InSync => "in step with the preset, read back",
        SyncState::Drift => "drifted from the preset",
        SyncState::Previewed => "drifted from the preset; a rehearsal showed the changes",
        SyncState::Waiting => "waiting for the quality sync to run",
        SyncState::Failed => "not in step after the quality sync ran",
        SyncState::Unreached => "not read back: it could not be read",
        SyncState::Conflict => "changed by something else after it was in step",
        SyncState::SourceUnavailable => "left as it was: the quality catalogue could not be read",
    };
    lines.spaced(format!(
        "{}'s quality profiles: {standing}.",
        synced.curator
    ));
    if let Some(why) = &synced.proof.why {
        lines.put(why.clone());
    }
    lines.extend(diff_lines(&synced.diff));
    if let Some(applied) = &synced.applied {
        lines.put(applied_line(applied));
    }
    lines
}

/// The lines a reapply replaced — or, rehearsed, would replace — under the sentence
/// saying so.
///
/// Absent where the report carries none, which is a reapply over a config already in
/// lemonfiber's own hand. The lines are the ones the core masked; nothing here
/// unmasks them, and nothing here decides what a credential is.
fn replaced(report: &QualityReport) -> Lines {
    let mut lines = Lines::default();
    let Some(edit) = &report.overwritten else {
        return lines;
    };
    lines.spaced(format!("What went, in {}:", edit.path));
    for line in edit.diff.lines() {
        lines.put(format!("  {line}"));
    }
    lines
}

/// One preset in force: what it applies to, what it means, and what it costs.
pub(super) fn preset_choice(choice: &PresetChoice) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "{}: {} — {}",
        choice.scope, choice.preset, choice.means
    ));
    lines.put(format!(
        "  {} · {} · {}",
        choice.resolution, choice.size_per_hour, choice.transcoding
    ));
    if choice.needs_transcoding_here {
        lines.put("  ⚠ this machine would have to transcode this in software");
    }
    lines
}

/// One audio-format choice, in the same shape as a preset choice but in format terms —
/// what it targets, its size, and the caveat worth knowing rather than a resolution.
pub(super) fn music_choice(choice: &MusicChoice) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "{}: {} — {}",
        choice.scope, choice.format, choice.means
    ));
    lines.put(format!(
        "  {} · {} · {}",
        choice.targets, choice.size_per_hour, choice.note
    ));
    lines
}

/// Choosing the audio format for music: the choice, then whether it was recorded or
/// rehearsed and what became of applying it to the music service.
pub(super) fn music(report: &MusicReport) -> Lines {
    let mut lines = music_choice(&report.choice);
    let repeated = report.replaces.as_ref() == Some(&report.choice);
    let told = |became: &str| {
        if repeated {
            report.changes.clone()
        } else {
            saved(became, Some(&report.changes))
        }
    };
    if matches!(
        report.disposition,
        Disposition::Rehearsed | Disposition::Pending
    ) {
        lines.spaced(told("Would save."));
        return lines;
    }
    lines.spaced(told("Saved."));
    match &report.outcome {
        None | Some(Triggered::Started) => {
            lines.put("Applied to the music service.");
        }
        Some(Triggered::NotStarted) => {
            lines.put("The music service is not up yet, so it was recorded but not applied — run this again once it is.");
        }
        Some(Triggered::Failed { detail }) => {
            lines.put(format!(
                "Recorded, but the music service refused the change: {detail}"
            ));
        }
    }
    lines
}

/// Upgrading existing content: the cost stated per media type first, then — once
/// confirmed — what each service was asked to do.
pub(super) fn upgrade(report: &UpgradeReport) -> Lines {
    let mut lines = Lines::default();
    if report.media.is_empty() {
        lines.put("No television or film service is set up, so there is nothing to upgrade.");
        return lines;
    }
    if report.confirmed {
        lines.put(
            "Upgrading existing content, each service re-searching against its own quality bar:",
        );
    } else {
        // The cost, and nothing done: a large operation stays behind a deliberate
        // confirmation.
        lines.put(
            "Upgrading existing content re-downloads your library at the chosen quality — a large, \
             bandwidth-expensive operation, potentially terabytes and hours to days. It would cost, \
             per media:",
        );
    }
    for media in &report.media {
        lines.put(format!(
            "  {}: {} — {}",
            media.media_type,
            media.preset,
            match &media.total {
                Total::Bytes(bytes) => humanize(*bytes),
                Total::Unknown(why) => format!("not known: {why}"),
            }
        ));
        match &media.outcome {
            None => {}
            Some(Triggered::Started) => lines.put("    ✓ re-search started"),
            Some(Triggered::NotStarted) => {
                lines.put(
                    "    · not started — the service is not up yet; run this again once it is",
                );
            }
            Some(Triggered::Failed { detail }) => lines.put(format!("    ✗ {detail}")),
        }
    }
    if !report.confirmed {
        lines.spaced("Nothing has been changed. Re-run with --confirm to go ahead.");
    }
    lines
}

mod subtitles;

/// A choice about how the media is held: the quality, the format music takes, or the
/// subtitles beside it.
pub(super) fn media_held(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Quality(report) => quality(report),
        Outcome::Music(report) => music(report),
        Outcome::Subtitles(report) => subtitles::subtitles(report),
        _ => Lines::default(),
    }
}

#[cfg(test)]
mod tests;
