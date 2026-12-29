//! How much of the record is kept, and what that leaves readable.
//!
//! The journal is appended to for the life of a machine and read whole on every history
//! and every recovery, so something has to bound it. What a bound costs is the oldest
//! changes, which is why it is stated wherever the record is read rather than left for an
//! operator to discover by looking for a change that is no longer there.

use std::collections::BTreeSet;

use super::{Change, Kind};
use crate::instant::{Instant, DAY};

/// How many runs of the record are kept.
///
/// Counted in runs rather than in changes because a run is the unit a reversal takes. A
/// bound that cut one in half would leave changes whose siblings are gone — classified as
/// reversible and not reversible in fact. A hundred covers years of ordinary maintenance
/// on one machine and keeps a file that is read whole, twice over, small enough to read in
/// one go.
pub const RUNS_KEPT: usize = 100;

/// The run a change belongs to.
///
/// The operation names the kind of run and every run of that kind reuses it; the surface
/// stamps one time for a whole run. The pair is what tells two of them apart.
fn run(change: &Change) -> (&str, Instant) {
    (&change.operation, change.at)
}

/// How many runs the record holds.
#[must_use]
pub fn runs(changes: &[Change]) -> usize {
    let mut seen: Vec<(&str, Instant)> = Vec::new();
    for change in changes {
        let run = run(change);
        if !seen.contains(&run) {
            seen.push(run);
        }
    }
    seen.len()
}

/// Which updates of a plugin the bound leaves alone, because they can still be undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// How many days after an update the version it replaced is kept.
    pub days: u32,
    /// Every plugin installed, or nothing where that cannot be read, which lets none go.
    pub installed: Option<BTreeSet<String>>,
}

impl Held {
    /// The run of the last update of each plugin still installed whose days are not over at
    /// the newest of `changes`.
    fn runs<'a>(&self, changes: &'a [Change]) -> Vec<(&'a str, Instant)> {
        let newest = changes.iter().map(|change| change.at).max();
        let mut seen = BTreeSet::new();
        changes
            .iter()
            .rev()
            .filter(|change| matches!(change.kind, Kind::Updated { .. }))
            .filter(|change| seen.insert(change.target.as_str()))
            .filter(|change| {
                let kept = u64::from(self.days).saturating_mul(DAY);
                newest.is_some_and(|newest| newest.since(change.at) < kept)
            })
            .filter(|change| {
                let installed = self.installed.as_ref();
                installed.is_none_or(|installed| installed.contains(&change.target))
            })
            .map(run)
            .collect()
    }
}

/// The changes still on record once the bound is applied, oldest first.
///
/// Walked from the newest end, so what survives is the most recent runs whole, and with them
/// the run of each update `held` names. A record already within the bound is returned
/// untouched.
#[must_use]
pub fn kept<'a>(changes: &'a [Change], held: Option<&Held>) -> Vec<&'a Change> {
    let cut = oldest(changes);
    let held = held.map_or_else(Vec::new, |held| held.runs(changes));
    changes
        .iter()
        .enumerate()
        .filter(|(index, change)| *index >= cut || held.contains(&run(change)))
        .map(|(_, change)| change)
        .collect()
}

/// Where the oldest of the runs the bound keeps begins.
fn oldest(changes: &[Change]) -> usize {
    let mut seen: Vec<(&str, Instant)> = Vec::new();
    for (index, change) in changes.iter().enumerate().rev() {
        let run = run(change);
        if seen.contains(&run) {
            continue;
        }
        if seen.len() == RUNS_KEPT {
            return index + 1;
        }
        seen.push(run);
    }
    0
}

/// How far back the record goes, as an operator reads it.
///
/// Said whether or not anything has been dropped, because a record that has been trimmed
/// and one that has always been short are the same list otherwise. A machine still inside
/// the bound is told so in as many words: what it is looking at is everything.
#[must_use]
pub fn horizon(changes: &[Change]) -> String {
    let held = runs(changes);
    if held < RUNS_KEPT {
        format!(
            "the last {RUNS_KEPT} runs of lemonfiber's own changes are kept; this record \
             holds {held} of them, so nothing has been dropped"
        )
    } else {
        let updates = if held > RUNS_KEPT {
            ", and each older update of a plugin that can still be undone"
        } else {
            ""
        };
        format!(
            "the last {RUNS_KEPT} runs of lemonfiber's own changes{updates}; anything older has \
             been dropped"
        )
    }
}

#[cfg(test)]
mod tests;
