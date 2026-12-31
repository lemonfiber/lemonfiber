//! Holding a curator's answers to what the catalogue gives its preset: the diff that
//! reconciling it would make, each difference a read-back finds, and where the sync stands.
//!
//! Made here from the two reads alone, the curator's and the sync's, so the proof never
//! rests on what the sync says it wrote.

use crate::model::{
    FormatContribution, LimitChange, ProfileLimit, ScoreChange, ScoreExplained, ScoreStanding,
    SyncDiff, SyncState,
};
use crate::ports::service::{FormatScore, Intended, Matched, Scored};

/// When lemonfiber last wrote the preset for one curator, last confirmed it, and last
/// rehearsed it, each in whole Unix seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Kept {
    /// When lemonfiber last wrote the sync's configuration for it.
    pub(crate) written: Option<u64>,
    /// When a read-back last confirmed it.
    pub(crate) confirmed: Option<u64>,
    /// When a rehearsal last computed its diff.
    pub(crate) previewed: Option<u64>,
}

/// What reconciling `held` to `intended` creates, changes and, only where `prune`, removes.
pub(crate) fn diff(held: &Scored, intended: &Intended, prune: bool) -> SyncDiff {
    let holds = |format: &str| held.formats.iter().any(|one| one.name == format);
    let mut diff = SyncDiff {
        formats_created: intended
            .formats
            .iter()
            .filter(|format| !holds(format))
            .cloned()
            .collect(),
        ..SyncDiff::default()
    };
    for profile in &intended.profiles {
        let Some(holding) = held.profiles.iter().find(|one| one.name == profile.name) else {
            diff.profiles_created.push(profile.name.clone());
            continue;
        };
        for (limit, from, to) in [
            (ProfileLimit::Minimum, holding.minimum, profile.minimum),
            (ProfileLimit::Cutoff, holding.cutoff, profile.cutoff),
        ] {
            if from != to {
                diff.limits_changed.push(LimitChange {
                    profile: profile.name.clone(),
                    limit,
                    from,
                    to,
                });
            }
        }
        for wanted in &profile.scores {
            let from = score_of(&holding.scores, &wanted.format);
            if from != Some(wanted.score) {
                diff.scores_changed.push(ScoreChange {
                    profile: profile.name.clone(),
                    format: wanted.format.clone(),
                    from,
                    to: wanted.score,
                });
            }
        }
    }
    if prune {
        diff.formats_removed = held
            .formats
            .iter()
            .filter(|format| !intended.formats.contains(&format.name))
            .map(|format| format.name.clone())
            .collect();
    }
    diff
}

/// Each way `held` differs from `intended`, in the operator's words: a format absent, a
/// profile absent, a profile scoring a format the curator lacks, and each score, minimum
/// and cutoff with what was expected and what was read.
pub(crate) fn differences(held: &Scored, intended: &Intended) -> Vec<String> {
    let holds = |format: &str| held.formats.iter().any(|one| one.name == format);
    let mut found: Vec<String> = intended
        .formats
        .iter()
        .filter(|format| !holds(format))
        .map(|format| format!("the custom format {format} is absent"))
        .collect();
    for profile in &intended.profiles {
        let Some(holding) = held.profiles.iter().find(|one| one.name == profile.name) else {
            found.push(format!("the quality profile {} is absent", profile.name));
            continue;
        };
        for (what, expected, read) in [
            ("minimum score", profile.minimum, holding.minimum),
            ("cutoff score", profile.cutoff, holding.cutoff),
        ] {
            if expected != read {
                found.push(format!(
                    "{} has a {what} of {read} where {expected} was expected",
                    profile.name
                ));
            }
        }
        for wanted in &profile.scores {
            if !holds(&wanted.format) {
                found.push(format!(
                    "{} scores the custom format {}, which the curator lacks",
                    profile.name, wanted.format
                ));
                continue;
            }
            match score_of(&holding.scores, &wanted.format) {
                Some(score) if score == wanted.score => {}
                Some(score) => found.push(format!(
                    "{} gives {} {score} where {} was expected",
                    profile.name, wanted.format, wanted.score
                )),
                None => found.push(format!(
                    "{} gives {} no score where {} was expected",
                    profile.name, wanted.format, wanted.score
                )),
            }
        }
    }
    found
}

/// When the sync's last run started, where it `failed` and did not sync the curator the sync
/// last `ran` against: a run that failed for another curator is no failure of this one.
pub(crate) fn missed(failed: Option<u64>, ran: Option<u64>) -> Option<u64> {
    failed.filter(|started| ran.is_none_or(|ran| ran < *started))
}

/// Whether the run that `missed` a curator started after what lemonfiber last `wrote` for it.
pub(crate) fn took_up(missed: Option<u64>, written: Option<u64>) -> bool {
    missed.is_some_and(|started| written.is_none_or(|written| written <= started))
}

/// Where the sync stands with a curator whose read-back found `differs`, given what was
/// `kept` of it, when the sync last `ran` against it and when a failed run `missed` it.
///
/// One lemonfiber wrote for after the sync last ran is waiting for it, whatever it holds.
/// Otherwise a curator that matches is in sync, and one that diverges after a run that
/// failed for it failed. One that diverges after a confirmation
/// with no write since is a conflict, one that diverges after the sync took a write up
/// failed, and otherwise it has drifted, or was previewed where a rehearsal is the newest
/// thing done to it.
pub(crate) fn state(differs: bool, kept: Kept, ran: Option<u64>, missed: Option<u64>) -> SyncState {
    if differs && took_up(missed, kept.written) {
        return SyncState::Failed;
    }
    if let Some(written) = kept.written {
        if ran.is_none_or(|ran| ran < written) {
            return SyncState::Waiting;
        }
    }
    if !differs {
        return SyncState::InSync;
    }
    let confirmed_since_written = match (kept.confirmed, kept.written) {
        (Some(confirmed), Some(written)) => confirmed >= written,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if confirmed_since_written {
        return SyncState::Conflict;
    }
    if kept.written.is_some() {
        return SyncState::Failed;
    }
    if kept.previewed.is_some() {
        return SyncState::Previewed;
    }
    SyncState::Drift
}

/// `asked` explained from what the curator matches the release against and the scores
/// it holds: each format with what the profile it parses the release under gives it, their
/// total, and how that stands against the profile's minimum and cutoff.
pub(crate) fn explain(held: &Scored, matched: &Matched, asked: ScoreExplained) -> ScoreExplained {
    let profile = matched
        .profile
        .and_then(|id| held.profiles.iter().find(|one| one.id == id));
    let formats: Vec<FormatContribution> = matched
        .formats
        .iter()
        .map(|format| FormatContribution {
            format: format.clone(),
            score: profile
                .and_then(|profile| score_of(&profile.scores, format))
                .unwrap_or(0),
        })
        .collect();
    let total = formats.iter().map(|one| one.score).sum();
    let Some(profile) = profile else {
        return ScoreExplained {
            formats,
            total,
            standing: ScoreStanding::Unprofiled,
            ..asked
        };
    };
    let standing = if total < profile.minimum {
        ScoreStanding::BelowMinimum
    } else if total < profile.cutoff {
        ScoreStanding::Taken
    } else {
        ScoreStanding::AtCutoff
    };
    ScoreExplained {
        profile: Some(profile.name.clone()),
        formats,
        total,
        minimum: Some(profile.minimum),
        cutoff: Some(profile.cutoff),
        standing,
        ..asked
    }
}

/// The score `scores` gives `format`, where it gives one.
fn score_of(scores: &[FormatScore], format: &str) -> Option<i32> {
    scores
        .iter()
        .find(|one| one.format == format)
        .map(|one| one.score)
}

#[cfg(test)]
mod tests;
