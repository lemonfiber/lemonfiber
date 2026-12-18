//! The metrics pipeline: each exporter the stack declares scraped every 30 seconds by a hosted
//! scraper, what it reads kept in the core's own store, and read by the operator as which
//! targets answered, which declared series are missing, and how much the store holds.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use lemonfiber_metrics::day::Day;

use crate::app::{Ctx, Hostable, Outcome};
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{MetricsReport, MetricsState, MetricsTarget, TargetState};

pub mod querying;
mod reading;
mod renderer;
mod scraping;
mod store;
mod targets;
#[cfg(test)]
mod tests;

use targets::{Target, Targets};

/// How long the scraper waits between scrapes.
const WAKE: Duration = Duration::from_secs(30);

/// How many scrape intervals may pass with no sample before the pipeline is stale.
const STALE_AFTER: u64 = 2;

/// What a metrics command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricsAction {
    /// Show where the metrics pipeline stands.
    Show,
    /// Scrape every target every 30 seconds for as long as it runs; on a rehearsal, nothing.
    Scrape,
}

/// Answer a metrics command.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(crate) async fn answered(ctx: &Ctx, action: MetricsAction) -> Result<Outcome, Box<Problem>> {
    if action == MetricsAction::Scrape && !ctx.dry_run {
        return scraping_on(ctx).await;
    }
    report(ctx).await.map(Outcome::Metrics)
}

/// Scrape for as long as the command runs: a wake every [`WAKE`], what each reads kept
/// only while this scraper holds the store, which it tries to take at each wake.
async fn scraping_on(ctx: &Ctx) -> Result<Outcome, Box<Problem>> {
    let store = store::at(ctx);
    let mut held = None;
    let mut open = store::Open::default();
    let mut last = None;
    loop {
        rested(last).await;
        last = Some(tokio::time::Instant::now());
        if held.is_none() {
            held = store.as_deref().and_then(store::held);
        }
        let kept = store.as_deref().filter(|_| held.is_some());
        woken(ctx, kept, &mut open).await;
    }
}

/// Wait out what is left of a [`WAKE`] since the wake that began at `last`; not at all before
/// the first.
async fn rested(last: Option<tokio::time::Instant>) {
    if let Some(began) = last {
        tokio::time::sleep(WAKE.saturating_sub(began.elapsed())).await;
    }
}

/// One wake: every target scraped at once and, where there is a store `kept` to, what each
/// read appended to its day's file, why each that failed did kept, and every day older than
/// the days kept deleted.
async fn woken(ctx: &Ctx, kept: Option<&Path>, open: &mut store::Open) {
    let targets = targets::of(ctx).unwrap_or_default();
    let at = ctx.seams.clock.now();
    let now = Instant::of(at);
    let at_ms = milliseconds(at);
    let scrapes = futures_util::future::join_all(
        targets
            .scraped
            .iter()
            .map(|target| scraping::scraped(ctx, target)),
    )
    .await;
    if let Some((store, today)) = kept.zip(now.day()) {
        let mut failed = BTreeMap::new();
        for (target, scraped) in targets.scraped.iter().zip(scrapes) {
            let _ = open.append(store, &target.service, today, at_ms, &scraped.samples);
            if let Some(why) = scraped.failed {
                failed.insert(target.service.clone(), why);
            }
        }
        store::keep_failed(store, &failed);
        store::forget_older(store, today, crate::settings::metrics_keep_days(ctx));
    }
    crate::app::watcher::checking::checked_in(ctx, crate::app::watcher::covering::METRICS).await;
}

/// `at` in milliseconds since the epoch, or before it where negative.
fn milliseconds(at: std::time::SystemTime) -> i64 {
    at.duration_since(std::time::UNIX_EPOCH).map_or_else(
        |before| -i64::try_from(before.duration().as_millis()).unwrap_or(i64::MAX),
        |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX),
    )
}

/// The metrics pipeline as it stands.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
async fn report(ctx: &Ctx) -> Result<MetricsReport, Box<Problem>> {
    let targets = targets::of(ctx)?;
    let store = store::at(ctx);
    let now = ctx.stamp();
    let today = now.day().unwrap_or(ctx.today());
    let keep_days = crate::settings::metrics_keep_days(ctx);
    let failed = store.as_deref().map(store::failed).unwrap_or_default();
    let mut listed: Vec<MetricsTarget> = targets
        .scraped
        .iter()
        .map(|target| {
            let read = store
                .as_deref()
                .map(|store| latest(store, &target.service, now))
                .unwrap_or_default();
            standing(target, &read, failed.get(&target.service))
        })
        .collect();
    listed.extend(targets.unmonitored.iter().map(|service| MetricsTarget {
        service: service.clone(),
        state: TargetState::Unmonitored,
        last_scrape: None,
        why: None,
        missing: Vec::new(),
        dropped: 0,
    }));
    listed.sort_by(|one, other| one.service.cmp(&other.service));
    let writable = store
        .as_deref()
        .is_some_and(|store| ctx.dry_run || store::writable(store));
    Ok(MetricsReport {
        state: state(&targets, &listed, writable, now),
        hosted: crate::app::hosting::keeping(ctx, Hostable::Metrics).await,
        targets: listed,
        keep_days,
        bytes: store.as_deref().map(store::bytes).unwrap_or_default(),
        projected_bytes: store
            .as_deref()
            .map(|store| store::projected(store, today, keep_days))
            .unwrap_or_default(),
        rehearsed: ctx.dry_run,
    })
}

/// The day `target` was last scraped on as of `now`: today's, or yesterday's where today
/// holds no scrape.
fn latest(store: &Path, target: &str, now: Instant) -> Day {
    let today = now
        .day()
        .map(|on| store::day(store, target, on))
        .unwrap_or_default();
    if today.last_scrape().is_some() {
        return today;
    }
    now.earlier(crate::instant::DAY)
        .day()
        .map_or(today, |on| store::day(store, target, on))
}

/// `target` as `day` holds it, with why its last scrape failed where it did.
fn standing(target: &Target, day: &Day, failed: Option<&String>) -> MetricsTarget {
    let own = scraping::own(target, scraping::UP);
    let up = day
        .series()
        .find(|(labels, _)| **labels == own)
        .and_then(|(_, points)| points.last())
        .is_some_and(|point| point.value.to_bits() == 1.0_f64.to_bits());
    let present = |name: &str| {
        day.series().any(|(labels, points)| {
            lemonfiber_metrics::labels::name(labels) == Some(name)
                && points.last().is_some_and(|point| !point.is_stale())
        })
    };
    MetricsTarget {
        service: target.service.clone(),
        state: if up {
            TargetState::Up
        } else {
            TargetState::Down
        },
        last_scrape: day
            .last_scrape()
            .and_then(|at| u64::try_from(at / 1000).ok())
            .map(Instant::from_seconds),
        why: failed.filter(|_| !up).cloned(),
        missing: target
            .metrics
            .series
            .iter()
            .filter(|name| !present(name))
            .cloned()
            .collect(),
        dropped: u64::try_from(day.dropped()).unwrap_or(u64::MAX),
    }
}

/// Where the pipeline stands: unconfigured where nothing is scraped, unconfigured-store where
/// the store cannot be written, stale where no target was scraped within two intervals of
/// `now`, partial where a target is down or misses a series it declares, and healthy otherwise.
fn state(
    targets: &Targets,
    listed: &[MetricsTarget],
    writable: bool,
    now: Instant,
) -> MetricsState {
    let newest = listed.iter().filter_map(|target| target.last_scrape).max();
    if targets.scraped.is_empty() {
        MetricsState::Unconfigured
    } else if !writable {
        MetricsState::UnconfiguredStore
    } else if newest.is_none_or(|newest| now.since(newest) > STALE_AFTER * WAKE.as_secs()) {
        MetricsState::Stale
    } else if listed
        .iter()
        .any(|target| target.state == TargetState::Down || !target.missing.is_empty())
    {
        MetricsState::Partial
    } else {
        MetricsState::Healthy
    }
}
