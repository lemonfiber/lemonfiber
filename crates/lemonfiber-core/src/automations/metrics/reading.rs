//! Every target's kept days as the series a query reads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use lemonfiber_manifest::Date;
use lemonfiber_metrics::day::{Day, Point};
use lemonfiber_metrics::labels::Labels;
use lemonfiber_metrics::query::{Source, Stored};

/// The store a query reads, where there is one.
pub(super) struct Kept {
    /// The metrics directory, where the context has a layout.
    pub(super) store: Option<PathBuf>,
}

impl Source for Kept {
    fn select(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
        most: usize,
    ) -> Option<Vec<Stored>> {
        let mut found: BTreeMap<Labels, Vec<Point>> = BTreeMap::new();
        let mut held: usize = 0;
        for day in self.days(from_ms, to_ms) {
            for (labels, points) in day.series().filter(|(labels, _)| wanted(labels)) {
                let inside: Vec<Point> = points
                    .iter()
                    .filter(|point| (from_ms..=to_ms).contains(&point.at_ms))
                    .copied()
                    .collect();
                held = held.saturating_add(inside.len());
                if held > most {
                    return None;
                }
                found.entry(labels.clone()).or_default().extend(inside);
            }
        }
        Some(
            found
                .into_iter()
                .filter(|(_, points)| !points.is_empty())
                .map(|(labels, mut points)| {
                    points.sort_by_key(|point| point.at_ms);
                    Stored { labels, points }
                })
                .collect(),
        )
    }

    fn labelled(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
    ) -> BTreeSet<Labels> {
        let mut found = BTreeSet::new();
        for day in self.days(from_ms, to_ms) {
            for (labels, points) in day.series().filter(|(labels, _)| wanted(labels)) {
                if !found.contains(labels)
                    && points
                        .iter()
                        .any(|point| (from_ms..=to_ms).contains(&point.at_ms))
                {
                    found.insert(labels.clone());
                }
            }
        }
        found
    }
}

impl Kept {
    /// The kept days from the one `from_ms` falls on to the one `to_ms` falls on.
    fn days(&self, from_ms: i64, to_ms: i64) -> impl Iterator<Item = Day> + '_ {
        self.store.iter().flat_map(move |store| {
            super::store::days_between(store, day_of(from_ms), day_of(to_ms))
        })
    }
}

/// The UTC day `at_ms` falls on, where a calendar holds it.
fn day_of(at_ms: i64) -> Option<Date> {
    Date::from_unix_seconds(at_ms.div_euclid(1000))
}
