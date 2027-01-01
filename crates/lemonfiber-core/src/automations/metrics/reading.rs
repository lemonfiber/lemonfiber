//! Every target's kept days as the samples a query reads, and the engine that answers one
//! from them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_manifest::Date;
use lemonfiber_metrics::day::Day;
use lunarlight_promql::{
    Engine, Labels, Metadata, Sample, Samples, SamplesError, Selection, Series,
};

use super::ticking::Ticking;
use crate::app::Ctx;

/// What answers the queries of one run, over the store where there is one.
pub(super) type Answering = Engine<Kept, Ticking>;

/// The engine that answers a query over `ctx`'s store, on its clock.
pub(super) fn engine(ctx: &Ctx) -> Answering {
    let kept = Kept {
        store: super::store::at(ctx),
    };
    Engine::new(kept, Ticking(Arc::clone(&ctx.seams.clock)))
}

/// The store a query reads, where there is one.
pub(super) struct Kept {
    /// The metrics directory, where the context has a layout.
    store: Option<PathBuf>,
}

impl Samples for Kept {
    async fn select(&self, selection: Selection) -> Result<Vec<Series>, SamplesError> {
        self.read(move |store| sampled(store, &selection)).await
    }

    async fn series(&self, selection: Selection) -> Result<Vec<Labels>, SamplesError> {
        self.read(move |store| labelled(store, &selection)).await
    }

    /// A day file keeps no type, unit or help of a metric.
    async fn metadata(&self, _: Option<String>, _: usize) -> Result<Vec<Metadata>, SamplesError> {
        Ok(Vec::new())
    }
}

impl Kept {
    /// What `reading` reads of the store, on a thread that may wait for the disk; nothing
    /// where there is no store.
    async fn read<T: Send + 'static>(
        &self,
        reading: impl FnOnce(&Path) -> Result<Vec<T>, SamplesError> + Send + 'static,
    ) -> Result<Vec<T>, SamplesError> {
        let Some(store) = self.store.clone() else {
            return Ok(Vec::new());
        };
        tokio::task::spawn_blocking(move || reading(&store))
            .await
            .unwrap_or(Err(SamplesError::Failed))
    }
}

/// Every series of `store` that `selection` asks for, with its samples in time order, a
/// moment held twice kept once; refused at the first past what it may answer with.
fn sampled(store: &Path, selection: &Selection) -> Result<Vec<Series>, SamplesError> {
    let mut found: BTreeMap<Labels, Vec<Sample>> = BTreeMap::new();
    let mut held: usize = 0;
    for day in days(store, selection) {
        for (labels, samples) in day.series() {
            let inside = within(samples, selection);
            let known = found.contains_key(labels);
            if inside.is_empty() || !(known || selection.selects(labels)?) {
                continue;
            }
            if !known && found.len() >= selection.most_series() {
                return Err(SamplesError::TooManySeries);
            }
            held = held.saturating_add(inside.len());
            if held > selection.most_samples() {
                return Err(SamplesError::TooManySamples);
            }
            found
                .entry(labels.clone())
                .or_default()
                .extend_from_slice(inside);
        }
    }
    Ok(found
        .into_iter()
        .map(|(labels, mut samples)| {
            samples.sort_by_key(|sample| sample.at);
            samples.dedup_by_key(|sample| sample.at);
            Series { labels, samples }
        })
        .collect())
}

/// The labels of every series of `store` that `selection` asks for, each once; refused at
/// the first past what it may answer with.
fn labelled(store: &Path, selection: &Selection) -> Result<Vec<Labels>, SamplesError> {
    let mut found: BTreeSet<Labels> = BTreeSet::new();
    for day in days(store, selection) {
        for (labels, samples) in day.series() {
            if found.contains(labels)
                || within(samples, selection).is_empty()
                || !selection.selects(labels)?
            {
                continue;
            }
            if found.len() >= selection.most_series() {
                return Err(SamplesError::TooManySeries);
            }
            found.insert(labels.clone());
        }
    }
    Ok(found.into_iter().collect())
}

/// Those of `samples`, in time order, that fall between the moments `selection` asks for.
fn within<'a>(samples: &'a [Sample], selection: &Selection) -> &'a [Sample] {
    let first = samples.partition_point(|sample| sample.at < selection.from());
    let past = samples.partition_point(|sample| sample.at <= selection.to());
    samples.get(first..past).unwrap_or_default()
}

/// The days kept in `store` from the one `selection` starts on to the one it ends on, read
/// one at a time.
fn days(store: &Path, selection: &Selection) -> impl Iterator<Item = Day> {
    super::store::days_between(store, day_of(selection.from()), day_of(selection.to()))
}

/// The UTC day `at_ms` falls on, where a calendar holds it.
fn day_of(at_ms: i64) -> Option<Date> {
    Date::from_unix_seconds(at_ms.div_euclid(1000))
}
