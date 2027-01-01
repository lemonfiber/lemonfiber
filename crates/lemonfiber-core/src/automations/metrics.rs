//! The metrics pipeline: each exporter the stack declares scraped every 30 seconds by a hosted
//! scraper, what it reads kept in the core's own store, and read by the operator as which
//! targets answered, which declared series are missing, and how much the store holds.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use lemonfiber_metrics::day::Day;
use lunarlight_promql::is_stale;

use crate::app::ctx::Wakes;
use crate::app::hosting::waking::reason;
use crate::app::{Ctx, Hostable, Outcome};
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{
    MetricsDashboardStanding, MetricsRenderer, MetricsReport, MetricsState, MetricsTarget,
    TargetState,
};

mod dashboards;
mod drawing;
mod lines;
mod proving;
pub mod querying;
mod reading;
mod renderer;
mod scraping;
mod store;
mod targets;
#[cfg(test)]
mod tests;
mod ticking;

use targets::{Target, Targets};

/// How long the scraper waits between scrapes.
pub(crate) const WAKE: Duration = Duration::from_secs(30);

/// How many scrape intervals may pass with no sample before the pipeline is stale.
const STALE_AFTER: u64 = 2;

/// What a metrics command asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetricsAction {
    /// Show where the metrics pipeline stands.
    Show,
    /// Scrape every target every 30 seconds for as long as it runs; on a rehearsal, nothing.
    Scrape,
    /// Write the dashboards again from the stack's definition, putting back what was changed
    /// by hand, provision the renderer from them where one is settled, and prove the pipeline.
    Regenerate,
    /// Prove the pipeline: every target up, every declared series held, every panel drawing
    /// something, and the renderer holding the generated dashboards.
    Prove,
    /// Draw one dashboard's panels over `range` whole seconds ending now, a day where none is
    /// given.
    Dashboard {
        /// The dashboard, by its name.
        name: String,
        /// The whole seconds it is drawn over, as they were written.
        range: Option<String>,
    },
}

/// Answer a metrics command.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(crate) async fn answered(ctx: &Ctx, action: MetricsAction) -> Result<Outcome, Box<Problem>> {
    match action {
        MetricsAction::Scrape if !ctx.dry_run => return scraping_on(ctx).await,
        MetricsAction::Show | MetricsAction::Scrape => {}
        MetricsAction::Regenerate => {
            regenerated(ctx).await?;
            proved(ctx).await?;
        }
        MetricsAction::Prove => proved(ctx).await?,
        MetricsAction::Dashboard { name, range } => {
            return drawing::drawn(ctx, &name, range.as_deref())
                .await
                .map(|drawn| Outcome::MetricsDashboard(Box::new(drawn)));
        }
    }
    report(ctx).await.map(Outcome::Metrics)
}

/// The pipeline's kept proof, where the stack declares an exporter to scrape.
pub(super) async fn proof(ctx: &Ctx) -> Option<crate::model::Proof> {
    let targets = targets::of(ctx).await.ok()?;
    if targets.scraped.is_empty() {
        return None;
    }
    let kept = store::at(ctx).as_deref().and_then(store::proved);
    Some(proving::Kept::proof(kept.as_ref()))
}

/// Where the generated dashboards are written, where the context has a layout.
fn dashboards_at(ctx: &Ctx) -> Option<std::path::PathBuf> {
    crate::app::targets::layout(ctx).map(|paths| paths.metrics_dashboards())
}

/// Every dashboard the stack's definition generates now.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
async fn generated(ctx: &Ctx) -> Result<Vec<lemonfiber_ports::service::Dashboard>, Box<Problem>> {
    let targets = targets::of(ctx).await?;
    let emitted = store::at(ctx)
        .as_deref()
        .map(store::emitted)
        .unwrap_or_default();
    Ok(dashboards::generated(&targets, &emitted))
}

/// Write the dashboards again, putting back what was changed by hand, and provision the
/// renderer from them where one is settled; on a rehearsal, write nothing and only ask the
/// renderer what provisioning would change.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read, or a dashboard's file
/// cannot be written.
async fn regenerated(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let generated = generated(ctx).await?;
    written(ctx, &generated, true)?;
    let _ = crate::seed::run::rerender(ctx).await;
    Ok(())
}

/// Write `generated` where the context has a layout and a store, putting back what was
/// changed by hand where `whole`; on a rehearsal, write nothing.
///
/// # Errors
///
/// Where a dashboard's file cannot be written.
fn written(
    ctx: &Ctx,
    generated: &[lemonfiber_ports::service::Dashboard],
    whole: bool,
) -> Result<(), Box<Problem>> {
    match dashboards_at(ctx).zip(store::at(ctx)) {
        Some((directory, store)) if !ctx.dry_run => {
            dashboards::write(&directory, &store, generated, whole).map(|_| ())
        }
        _ => Ok(()),
    }
}

/// Hold `renderer` to the dashboards the stack generates, writing any not yet written, and
/// provisioning it again where `whole`, or where it holds others or its key no longer fits:
/// what that came to, or why it could not be.
pub(crate) async fn rendering_seeded(
    ctx: &Ctx,
    renderer: &dyn lemonfiber_ports::service::Rendering,
    whole: bool,
) -> Result<lemonfiber_ports::service::Handed, String> {
    let generated = generated(ctx).await.map_err(|problem| problem.summary)?;
    let _ = written(ctx, &generated, false);
    renderer::provisioned(ctx, renderer, &generated, whole).await
}

/// Each panel of `dashboards` that draws nothing from the store now, by its dashboard's name.
async fn drawing_nothing(
    ctx: &Ctx,
    dashboards: &[lemonfiber_ports::service::Dashboard],
) -> BTreeMap<String, Vec<String>> {
    let (engine, dashboards) = (reading::engine(ctx), dashboards.to_vec());
    let now = milliseconds(ctx.seams.clock.now());
    reading::apart(async move { proving::empty_panels(&engine, &dashboards, now).await }).await
}

/// Run the proof and keep what it came to; on a rehearsal, keep nothing.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read, or the proof cannot
/// be kept.
async fn proved(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let checked = ctx.seconds();
    let Some(store) = store::at(ctx) else {
        return Ok(());
    };
    let report = report(ctx).await?;
    let generated = generated(ctx).await?;
    let empty = drawing_nothing(ctx, &generated).await;
    let (_, _, fillers) = crate::seed::run::read_managed(ctx)?;
    let rendered = match renderer::asked(ctx, &fillers).await {
        None => proving::Rendered::Unsettled,
        Some((_, renderer)) => match renderer.dashboards().await {
            Ok(held) => proving::Rendered::Held(proving::drifted(&held, &generated)),
            Err(failure) => proving::Rendered::Unasked(failure.to_string()),
        },
    };
    let came_to = if store.is_dir() || report.state == MetricsState::Unconfigured {
        proving::came_to(&report.targets, &empty, &rendered)
    } else {
        crate::automations::kept::Came::Unknown {
            why: "the metrics store could not be read".to_owned(),
        }
    };
    if ctx.dry_run {
        return Ok(());
    }
    store::keep_proved(
        &store,
        &proving::Kept {
            checked,
            came_to,
            renderer_drifted: match rendered {
                proving::Rendered::Held(drifted) => drifted,
                proving::Rendered::Unsettled | proving::Rendered::Unasked(_) => Vec::new(),
            },
        },
    )
}

/// Scrape for as long as the command runs: a wake every [`WAKE`], what each reads kept
/// only while this scraper holds the store, which it tries to take at each wake. While
/// another holds it, that one keeps what the wakes come to, and this one says nothing.
/// Beside it, the address the stack's services reach the core at is kept served.
async fn scraping_on(ctx: &Ctx) -> Result<Outcome, Box<Problem>> {
    let _listening =
        crate::listener::Keeping::beside(ctx.clone(), crate::listener::Holder::Metrics);
    let store = store::at(ctx);
    let mut held = None;
    let mut open = store::Open::default();
    let mut last = None;
    let mut wakes = Wakes::of(ctx, crate::app::watcher::covering::METRICS).await;
    loop {
        rested(last).await;
        last = Some(tokio::time::Instant::now());
        if held.is_none() {
            held = store.as_deref().and_then(store::held);
        }
        let kept = store.as_deref().filter(|_| held.is_some());
        let Some(now) = wakes.next().await else {
            continue;
        };
        let why = woken(&now, kept, &mut open).await;
        if kept.is_some() || !store.as_deref().is_some_and(store::writable) {
            wakes.came_to(&now, why).await;
        }
    }
}

/// Why a wake came to nothing where the store cannot be written.
const UNWRITABLE: &str = "What it reads cannot be kept: the metrics store cannot be written.";

/// Why a wake came to nothing where part of what it read was not kept.
const LOST: &str = "Not everything it read could be kept in the metrics store.";

/// Wait out what is left of a [`WAKE`] since the wake that began at `last`; not at all before
/// the first.
async fn rested(last: Option<tokio::time::Instant>) {
    if let Some(began) = last {
        tokio::time::sleep(WAKE.saturating_sub(began.elapsed())).await;
    }
}

/// One wake: every target scraped at once and, where there is a store `kept` to, what each
/// read appended to its day's file, why each that failed did kept, the dashboards it changes
/// written and handed to the renderer, and every day older than the days kept deleted. The
/// dashboards stay as they are where what is in the stack here could not be read.
///
/// Answers why it came to nothing where it did: a target that does not answer is no such
/// reason, since what it failed by is kept for the reading to say.
async fn woken(ctx: &Ctx, kept: Option<&Path>, open: &mut store::Open) -> Option<&'static str> {
    let (targets, mut why) = match targets::of(ctx).await {
        Ok(targets) => (targets, None),
        Err(problem) => (
            Targets {
                unread: true,
                ..Targets::default()
            },
            Some(reason(&problem)),
        ),
    };
    let at = ctx.seams.clock.now();
    let now = Instant::of(at);
    let at_ms = milliseconds(at);
    let mut emitted = kept.map(store::emitted).unwrap_or_default();
    let scrapes = futures_util::future::join_all(
        targets
            .scraped
            .iter()
            .map(|target| scraping::scraped(ctx, target, emitted.get(&target.service))),
    )
    .await;
    if let Some((store, today)) = kept.zip(now.day()) {
        let mut failed = BTreeMap::new();
        for (target, scraped) in targets.scraped.iter().zip(scrapes) {
            if open
                .append(store, &target.service, today, at_ms, &scraped.samples)
                .is_err()
            {
                why = Some(LOST);
            }
            if let Some(why) = scraped.failed {
                failed.insert(target.service.clone(), why);
            }
            if let Some(read) = scraped.emitted {
                emitted.insert(target.service.clone(), read);
            }
        }
        if let Ok(every) = targets::every(ctx) {
            emitted.retain(|service, _| every.scraped.iter().any(|one| &one.service == service));
        }
        store::keep_failed(store, &failed);
        store::keep_emitted(store, &emitted);
        if let Some(directory) = dashboards_at(ctx).filter(|_| !targets.unread) {
            let generated = dashboards::generated(&targets, &emitted);
            if dashboards::write(&directory, store, &generated, false).unwrap_or(false) {
                crate::seed::run::follow(ctx).await;
            }
        }
        store::forget_older(store, today, crate::settings::metrics_keep_days(ctx));
        return why;
    }
    Some(why.unwrap_or(UNWRITABLE))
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
    let targets = targets::of(ctx).await?;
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
    let emitted = store.as_deref().map(store::emitted).unwrap_or_default();
    let generated = dashboards::generated(&targets, &emitted);
    let empty = drawing_nothing(ctx, &generated).await;
    let drifted = dashboards_at(ctx)
        .zip(store.as_deref())
        .map(|(directory, store)| dashboards::standing(&directory, store, &generated).drifted)
        .unwrap_or_default();
    let kept = store.as_deref().and_then(store::proved);
    let renderer = crate::seed::run::settled_fillers(ctx)
        .and_then(|fillers| {
            let (filler, _) =
                fillers.filling(lemonfiber_contract::capabilities::metrics::render::CAPABILITY)?;
            Some(filler.brought_by().unwrap_or(&filler.id).to_owned())
        })
        .map(|service| MetricsRenderer {
            service,
            drifted: kept
                .as_ref()
                .map(|kept| kept.renderer_drifted.clone())
                .unwrap_or_default(),
        });
    let reached = crate::companion::network_address(ctx).await;
    let dashboards: Vec<MetricsDashboardStanding> = generated
        .iter()
        .map(|dashboard| MetricsDashboardStanding {
            name: dashboard.name.clone(),
            title: dashboard.title.clone(),
            empty: empty.get(&dashboard.name).cloned().unwrap_or_default(),
            drifted: drifted.contains(&dashboard.name),
            address: drawn_at(reached.as_deref(), &dashboard.name),
        })
        .collect();
    let whole = dashboards
        .iter()
        .all(|one| one.empty.is_empty() && !one.drifted)
        && renderer
            .as_ref()
            .is_none_or(|renderer| renderer.drifted.is_empty());
    Ok(MetricsReport {
        state: state(&targets, &listed, writable, whole, now),
        proof: proving::Kept::proof(kept.as_ref()),
        hosted: crate::app::hosting::keeping(ctx, Hostable::Metrics).await,
        targets: listed,
        dashboards,
        renderer,
        keep_days,
        bytes: store.as_deref().map(store::bytes).unwrap_or_default(),
        projected_bytes: store
            .as_deref()
            .map(|store| store::projected(store, today, keep_days))
            .unwrap_or_default(),
        rehearsed: ctx.dry_run,
        unaddressed: reached.is_none().then(|| UNADDRESSED.to_owned()),
    })
}

/// The path segment the web surface draws a dashboard under, before its name.
const DRAWN_AT: &str = "metrics";

/// Why no dashboard has an address another device can open.
const UNADDRESSED: &str = "Nothing has served the web interface encrypted on your network yet, \
    so no dashboard has an address another device can open. Serve the web interface on your \
    network, encrypted and on a port that stays the same, to give each one.";

/// Where the web surface draws the dashboard `name`: under the address it was served at
/// encrypted on the network, then `/metrics/<name>`, the name one path segment. Nothing
/// where it has no such address.
fn drawn_at(reached: Option<&str>, name: &str) -> Option<String> {
    let mut at = url::Url::parse(reached?).ok()?;
    at.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .extend([DRAWN_AT, name]);
    Some(at.into())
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
        .and_then(|(_, samples)| samples.last())
        .is_some_and(|sample| sample.value.to_bits() == 1.0_f64.to_bits());
    let present = |name: &str| {
        day.series().any(|(labels, samples)| {
            labels.metric() == name && samples.last().is_some_and(|sample| !is_stale(sample.value))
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
/// `now`, partial where a target is down or misses a series it declares or the dashboards are
/// not `whole`, and healthy otherwise.
fn state(
    targets: &Targets,
    listed: &[MetricsTarget],
    writable: bool,
    whole: bool,
    now: Instant,
) -> MetricsState {
    let newest = listed.iter().filter_map(|target| target.last_scrape).max();
    if targets.scraped.is_empty() {
        MetricsState::Unconfigured
    } else if !writable {
        MetricsState::UnconfiguredStore
    } else if newest.is_none_or(|newest| now.since(newest) > STALE_AFTER * WAKE.as_secs()) {
        MetricsState::Stale
    } else if !whole
        || listed
            .iter()
            .any(|target| target.state == TargetState::Down || !target.missing.is_empty())
    {
        MetricsState::Partial
    } else {
        MetricsState::Healthy
    }
}
