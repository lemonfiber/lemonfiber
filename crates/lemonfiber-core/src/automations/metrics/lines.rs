//! What each line of a series is named by: the fewest labels that tell its lines apart, so no
//! two lines of a panel read the same and none repeats what they share.

use std::collections::BTreeSet;

use lemonfiber_metrics::labels::{is_label_name, Labels, NAME};
use serde::{Deserialize, Serialize};

use super::scraping::{INSTANCE, JOB};

/// The labels every line of a target's series shares, which tell none of them apart.
const SHARED: [&str; 3] = [NAME, JOB, INSTANCE];

/// What the lines of one series are named by.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Named {
    /// The labels that name them; none where the series has had one line at most.
    pub(super) by: Vec<String>,
    /// Each set of labels that named them until it no longer told them apart.
    pub(super) outgrown: Vec<Vec<String>>,
}

impl Named {
    /// What names `lines`, named by this until now: the same where it still does, and
    /// otherwise the one label or the two that do, the shortest to read first, and every label
    /// that differs where no two do, never by labels that are outgrown.
    pub(super) fn onto(&self, lines: &[&Labels]) -> Self {
        let differing = differing(lines);
        let apart = distinct(lines, &differing);
        let by: Vec<&str> = self.by.iter().map(String::as_str).collect();
        if lines.is_empty() || names(lines, &by, apart) {
            return self.clone();
        }
        let mut outgrown = self.outgrown.clone();
        if !self.by.is_empty() {
            outgrown.push(self.by.clone());
        }
        let alone = differing.iter().map(|label| vec![*label]);
        let paired = differing.iter().enumerate().flat_map(|(at, first)| {
            differing
                .iter()
                .skip(at + 1)
                .map(move |second| vec![*first, *second])
        });
        let fits = |labels: &Vec<&str>| {
            names(lines, labels, apart) && !outgrown.iter().any(|gone| gone == labels)
        };
        let by = shortest(lines, alone.filter(fits))
            .or_else(|| shortest(lines, paired.filter(fits)))
            .map_or_else(
                || every(lines, &differing, &outgrown),
                |labels| owned(&labels),
            );
        Self { by, outgrown }
    }
}

/// Every label of `lines` that is `differing` and every one of the `outgrown` sets, with the
/// target's own where one line would hold none of them; none where there is nothing to name.
fn every(lines: &[&Labels], differing: &[&str], outgrown: &[Vec<String>]) -> Vec<String> {
    if differing.is_empty() && outgrown.is_empty() {
        return Vec::new();
    }
    let mut labels: BTreeSet<&str> = differing.iter().copied().collect();
    labels.extend(outgrown.iter().flatten().map(String::as_str));
    if !held(lines, &labels.iter().copied().collect::<Vec<_>>()) {
        labels.insert(JOB);
    }
    labels.into_iter().map(str::to_owned).collect()
}

/// Whether `labels` name each of `lines`, which are `apart` in all, and no two alike: no label
/// names one line alone.
fn names(lines: &[&Labels], labels: &[&str], apart: usize) -> bool {
    if labels.is_empty() {
        return apart <= 1;
    }
    distinct(lines, labels) == apart && held(lines, labels)
}

/// Whether each of `lines` holds one of `labels`.
fn held(lines: &[&Labels], labels: &[&str]) -> bool {
    lines
        .iter()
        .all(|line| labels.iter().any(|label| !value(line, label).is_empty()))
}

/// The one of `sets` that names `lines` in the fewest characters, the first by its labels
/// where two do.
fn shortest<'a>(
    lines: &[&Labels],
    sets: impl Iterator<Item = Vec<&'a str>>,
) -> Option<Vec<&'a str>> {
    sets.min_by_key(|labels| (written(lines, labels), labels.clone()))
}

/// Each label a query can name whose value is not the same on every one of `lines`, by name.
fn differing<'a>(lines: &[&'a Labels]) -> Vec<&'a str> {
    let every: BTreeSet<&str> = lines
        .iter()
        .flat_map(|line| line.keys())
        .map(String::as_str)
        .filter(|label| !SHARED.contains(label) && is_label_name(label))
        .collect();
    every
        .into_iter()
        .filter(|label| distinct(lines, &[*label]) > 1)
        .collect()
}

/// How many of `lines` read differently by `labels` alone.
fn distinct(lines: &[&Labels], labels: &[&str]) -> usize {
    lines
        .iter()
        .map(|line| {
            labels
                .iter()
                .map(|label| value(line, label))
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>()
        .len()
}

/// How many characters `lines` take when named by `labels`.
fn written(lines: &[&Labels], labels: &[&str]) -> usize {
    lines
        .iter()
        .flat_map(|line| {
            labels
                .iter()
                .map(|label| value(line, label).chars().count())
        })
        .sum()
}

/// What `line` holds under `label`, a label it does not hold reading as an empty one.
fn value<'a>(line: &'a Labels, label: &str) -> &'a str {
    line.get(label).map_or("", String::as_str)
}

/// `labels` as they are kept.
fn owned(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|label| (*label).to_owned()).collect()
}
