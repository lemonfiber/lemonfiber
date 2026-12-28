//! What each line of a series is named by: the fewest labels that tell its lines apart, so no
//! two lines of a panel read the same and none repeats what they share.

use std::collections::BTreeSet;

use lemonfiber_metrics::labels::{is_label_name, Labels, NAME};

use super::scraping::{INSTANCE, JOB};

/// The labels every line of a target's series shares, which tell none of them apart.
const SHARED: [&str; 3] = [NAME, JOB, INSTANCE];

/// The labels that name `lines`: those `before` named them by where they still tell every line
/// apart, and otherwise the one label or the two that do, the shortest to read first, or every
/// label that differs where no two do. None where there is nothing to tell apart.
pub(super) fn named_by(lines: &[&Labels], before: &[String]) -> Vec<String> {
    let differing = differing(lines);
    let apart = distinct(lines, &differing);
    let before: Vec<&str> = before.iter().map(String::as_str).collect();
    let still = before
        .iter()
        .all(|label| lines.iter().any(|line| !value(line, label).is_empty()));
    if lines.is_empty() || (still && distinct(lines, &before) == apart) {
        return owned(&before);
    }
    let alone = differing.iter().map(|label| vec![*label]);
    let paired = differing.iter().enumerate().flat_map(|(at, first)| {
        differing
            .iter()
            .skip(at + 1)
            .map(move |second| vec![*first, *second])
    });
    shortest(lines, alone, apart)
        .or_else(|| shortest(lines, paired, apart))
        .map_or_else(|| owned(&differing), |labels| owned(&labels))
}

/// The one of `sets` that tells `lines` into `apart` lines in the fewest characters, the first
/// by its labels where two do.
fn shortest<'a>(
    lines: &[&Labels],
    sets: impl Iterator<Item = Vec<&'a str>>,
    apart: usize,
) -> Option<Vec<&'a str>> {
    sets.filter(|labels| distinct(lines, labels) == apart)
        .min_by_key(|labels| (written(lines, labels), labels.clone()))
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
