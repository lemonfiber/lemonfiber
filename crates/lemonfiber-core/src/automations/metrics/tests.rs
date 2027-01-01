//! The metrics pipeline on a machine whose stack holds exporters.

use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_manifest::container::Metrics;
use lemonfiber_metrics::labels::Labels;

use super::targets::{Declared, Target, Targets, derived};
use super::{
    MetricsAction, UNADDRESSED, WAKE, answered, drawn_at, latest, scraping, standing, state, store,
    woken,
};
use crate::app::{Ctx, Outcome};
use crate::instant::{DAY, Instant};
use crate::model::{MetricsReport, MetricsState, MetricsTarget, TargetState};
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::{Reporting, a_placed, an_installed};
use crate::topology::{Placed, Topology};

mod drawing;
mod lines;
mod naming;
mod provisioning;
mod querying;
mod rendered;
mod storing;
mod unstarted;
mod waking;

/// The exporter of Sonarr's queue, answering.
const SONARR: &str = "sonarr-exporter";

/// The exporter of Radarr's queue, answering with an error.
const RADARR: &str = "radarr-exporter";

/// The page Sonarr's exporter answers.
const PAGE: &str = "# TYPE sonarr_queue_total counter\n\
                    sonarr_queue_total{job=\"theirs\"} 12\n\
                    sonarr_up 1\n";

fn exporter(port: u16, series: &[&str]) -> Metrics {
    Metrics {
        port,
        path: "/metrics".to_owned(),
        series: series.iter().map(|name| (*name).to_owned()).collect(),
    }
}

fn target(service: &str, published_by: &str) -> Target {
    Target {
        service: service.to_owned(),
        metrics: exporter(9707, &["sonarr_queue_total"]),
        published_by: published_by.to_owned(),
        drawn_as: service.to_owned(),
    }
}

fn declared<'a>(
    service: &'a str,
    metrics: Option<&'a Metrics>,
    fronts: Option<&'a str>,
) -> Declared<'a> {
    Declared {
        service,
        metrics,
        fronts,
    }
}

/// A machine holding one plugin of `exporters`, each a service and the exporter it declares,
/// whose engine publishes each as `forwarded` and whose transport answers as `http` does.
fn machine(
    name: &str,
    exporters: &[(&str, Option<Metrics>)],
    forwarded: &[(&str, &str, u16, u16)],
    http: Arc<Fake>,
) -> (Scratch, Ctx) {
    let placed = exporters
        .iter()
        .map(|(service, metrics)| {
            let mut placed = a_placed(service, &[], None);
            placed.fields.metrics.clone_from(metrics);
            placed
        })
        .collect();
    machine_of(
        name,
        vec![an_installed("exporters", placed)],
        forwarded,
        http,
    )
}

/// A machine holding `installed` beside a stack that declares no exporter, whose engine runs
/// each of their services and publishes them as `forwarded`, and whose transport answers as
/// `http` does.
fn machine_of(
    name: &str,
    installed: Vec<crate::plugin::Installed>,
    forwarded: &[(&str, &str, u16, u16)],
    http: Arc<Fake>,
) -> (Scratch, Ctx) {
    let project = Scratch::new(name);
    let services: Vec<&str> = installed
        .iter()
        .flat_map(|plugin| plugin.services.iter().map(|placed| placed.service.as_str()))
        .collect();
    let engine =
        Reporting::holding(&services, Lifecycle::Running, Health::Healthy).forwarding(forwarded);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::unmetered())
        .engine(Arc::new(engine))
        .build()
        .with_http(http);
    ctx.settings.env_file = Some(project.join(".env"));
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    let mut register = crate::plugin::Register::empty();
    for plugin in installed {
        let _ = register.record(plugin);
    }
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::write(kept, register.to_json().unwrap_or_default());
    }
    (project, ctx)
}

/// A machine whose Sonarr exporter answers its page and whose Radarr exporter answers 500.
fn exporting(name: &str) -> (Scratch, Ctx) {
    machine(
        name,
        &[
            (
                SONARR,
                Some(exporter(9707, &["sonarr_queue_total", "sonarr_gone"])),
            ),
            (RADARR, Some(exporter(9708, &["radarr_queue_total"]))),
            ("plain", None),
        ],
        &[
            (SONARR, "127.0.0.1", 49_153, 9707),
            (RADARR, "127.0.0.1", 49_154, 9708),
        ],
        Fake::by_path(vec![
            (":49153/metrics", Answer::reply(200, PAGE)),
            (":49154/metrics", Answer::reply(500, "")),
        ]),
    )
}

async fn shown(ctx: &Ctx, action: MetricsAction) -> Option<MetricsReport> {
    match answered(ctx, action).await {
        Ok(Outcome::Metrics(report)) => Some(report),
        _ => None,
    }
}

fn listed<'a>(report: &'a MetricsReport, service: &str) -> Option<&'a MetricsTarget> {
    report
        .targets
        .iter()
        .find(|target| target.service == service)
}

#[test]
fn each_service_declaring_an_exporter_is_scraped_where_its_network_is_published() {
    let sonarr = exporter(9707, &["sonarr_queue_total"]);
    let inside = exporter(9708, &["qbittorrent_up"]);
    let topology = Topology {
        placed: BTreeMap::from([
            (
                "qbit-exporter".to_owned(),
                Placed::Inside("gluetun".to_owned()),
            ),
            (
                "gluetun".to_owned(),
                Placed::Inside("gluetun-fence".to_owned()),
            ),
        ]),
        ..Topology::default()
    };
    let targets = derived(
        [
            ("sonarr-exporter", Some(&sonarr)),
            ("qbit-exporter", Some(&inside)),
            ("sonarr", None),
            ("sonarr", None),
            ("sonarr-exporter", None),
            ("sonarr-exporter", Some(&sonarr)),
        ]
        .into_iter()
        .map(|(service, metrics)| declared(service, metrics, None)),
        &topology,
    );
    assert_eq!(
        targets
            .scraped
            .iter()
            .map(|target| (target.service.as_str(), target.published_by.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("qbit-exporter", "gluetun-fence"),
            ("sonarr-exporter", "sonarr-exporter")
        ]
    );
    assert_eq!(targets.unmonitored, vec!["sonarr".to_owned()]);
    assert_eq!(
        targets.scraped.first().map(Target::instance),
        Some("qbit-exporter:9708".to_owned())
    );
}

#[tokio::test]
async fn a_wake_scrapes_each_target_and_the_read_names_each_up_down_or_unmonitored() {
    let (_project, ctx) = exporting("metrics-wake");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    woken(&ctx, Some(&kept), &mut open).await;

    let report = shown(&ctx, MetricsAction::Show)
        .await
        .unwrap_or_else(|| unreachable!());
    assert_eq!(report.state, MetricsState::Partial);
    assert!(!report.hosted);
    assert_eq!(report.unaddressed.as_deref(), Some(UNADDRESSED));
    assert!(report.dashboards.iter().all(|one| one.address.is_none()));
    assert_eq!(report.keep_days, 30);
    assert!(report.bytes > 0);
    assert_eq!(report.projected_bytes, report.bytes * 30);
    let sonarr = listed(&report, SONARR).unwrap_or_else(|| unreachable!());
    assert_eq!(sonarr.state, TargetState::Up);
    assert_eq!(sonarr.missing, vec!["sonarr_gone".to_owned()]);
    assert_eq!(sonarr.why, None);
    assert_eq!(sonarr.last_scrape, Some(ctx.stamp()));
    let radarr = listed(&report, RADARR).unwrap_or_else(|| unreachable!());
    assert_eq!(radarr.state, TargetState::Down);
    assert_eq!(radarr.missing, vec!["radarr_queue_total".to_owned()]);
    assert_eq!(
        radarr.why.as_deref(),
        Some("its exporter answered 500 at http://127.0.0.1:49154/metrics")
    );
    assert_eq!(
        listed(&report, "plain").map(|plain| plain.state),
        Some(TargetState::Unmonitored)
    );

    let today = ctx.stamp().day().unwrap_or_else(|| unreachable!());
    let day = store::day(&kept, SONARR, today);
    let series: Vec<&Labels> = day.series().map(|(labels, _)| labels).collect();
    let queue = series
        .iter()
        .find(|labels| labels.get("__name__").map(String::as_str) == Some("sonarr_queue_total"))
        .unwrap_or_else(|| unreachable!());
    assert_eq!(queue.get("job").map(String::as_str), Some(SONARR));
    assert_eq!(
        queue.get("exported_job").map(String::as_str),
        Some("theirs")
    );
    assert_eq!(
        queue.get("instance").map(String::as_str),
        Some("sonarr-exporter:9707")
    );
    assert!(series.iter().any(
        |labels| labels.get("__name__").map(String::as_str) == Some("scrape_duration_seconds")
    ));
}

#[tokio::test]
async fn a_stack_declaring_no_exporter_is_unconfigured_and_one_never_scraped_is_stale() {
    let (_project, ctx) = machine("metrics-none", &[("plain", None)], &[], Fake::silent());
    let report = shown(&ctx, MetricsAction::Show).await;
    assert_eq!(
        report.map(|report| report.state),
        Some(MetricsState::Unconfigured)
    );

    let (_project, ctx) = exporting("metrics-never");
    let report = shown(&ctx, MetricsAction::Show).await;
    assert_eq!(report.map(|report| report.state), Some(MetricsState::Stale));
}

#[tokio::test]
async fn a_store_that_cannot_be_written_is_scraped_but_not_kept() {
    let (_project, mut ctx) = exporting("metrics-unwritable");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let _ = std::fs::create_dir_all(kept.parent().unwrap_or(&kept));
    let _ = std::fs::write(&kept, "a file where the store goes");
    let mut open = store::Open::default();
    let why = woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(why, Some(super::LOST));
    let report = shown(&ctx, MetricsAction::Show).await;
    assert_eq!(
        report.map(|report| report.state),
        Some(MetricsState::UnconfiguredStore)
    );

    ctx.dry_run = true;
    let rehearsed = shown(&ctx, MetricsAction::Prove).await;
    assert_eq!(rehearsed.map(|report| report.proof.checked), Some(None));
}

#[tokio::test]
async fn a_rehearsed_scrape_scrapes_nothing_and_keeps_nothing() {
    let (_project, mut ctx) = exporting("metrics-rehearsed");
    ctx.dry_run = true;
    let report = shown(&ctx, MetricsAction::Scrape)
        .await
        .unwrap_or_else(|| unreachable!());
    assert!(report.rehearsed);
    assert_eq!(report.bytes, 0);
}

#[tokio::test(start_paused = true)]
async fn the_scraper_wakes_every_thirty_seconds_and_keeps_only_while_it_holds_the_store() {
    let (_project, ctx) = exporting("metrics-scraping");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let today = ctx.stamp().day().unwrap_or_else(|| unreachable!());
    let lock = store::held(&kept);
    assert!(lock.is_some());
    let ran = tokio::time::timeout(WAKE / 2, answered(&ctx, MetricsAction::Scrape)).await;
    assert!(ran.is_err());
    assert_eq!(store::day(&kept, SONARR, today).last_scrape(), None);
    drop(lock);

    let ran = tokio::time::timeout(WAKE + WAKE / 2, answered(&ctx, MetricsAction::Scrape)).await;
    assert!(ran.is_err());
    assert_eq!(
        store::day(&kept, SONARR, today).last_scrape(),
        Some(super::milliseconds(ctx.seams.clock.now()))
    );
}

#[tokio::test]
async fn a_machine_with_nowhere_to_keep_metrics_is_scraped_but_not_kept() {
    let (_project, mut ctx) = exporting("metrics-nowhere");
    ctx.settings.stack_dir = None;
    assert!(store::at(&ctx).is_none());
    let mut open = store::Open::default();
    woken(&ctx, None, &mut open).await;
    let report = shown(&ctx, MetricsAction::Show).await;
    assert_eq!(
        report.as_ref().map(|report| report.state),
        Some(MetricsState::UnconfiguredStore)
    );
    assert_eq!(report.map(|report| report.bytes), Some(0));
    assert!(shown(&ctx, MetricsAction::Prove).await.is_some());
    assert!(shown(&ctx, MetricsAction::Regenerate).await.is_some());
}

#[tokio::test]
async fn scraping_says_why_each_target_could_not_be_read() {
    let (_project, ctx) = machine(
        "metrics-failing",
        &[
            ("unpublished", Some(exporter(9707, &["up"]))),
            ("silent", None),
            ("garbled", None),
        ],
        &[
            ("silent", "127.0.0.1", 49_160, 9707),
            ("garbled", "127.0.0.1", 49_161, 9707),
        ],
        Fake::by_path(vec![(":49161/metrics", Answer::reply(200, "9bad 1\n"))]),
    );
    for (published_by, says) in [
        (
            "unpublished",
            "unpublished publishes no port on this machine's loopback for 9707",
        ),
        (
            "silent",
            "its exporter did not answer at http://127.0.0.1:49160/metrics",
        ),
        (
            "garbled",
            "its exporter's page could not be read: line 1: 9bad is no series name",
        ),
    ] {
        let scraped = scraping::scraped(&ctx, &target("one", published_by), None).await;
        assert_eq!(scraped.failed.as_deref(), Some(says), "{published_by}");
        assert_eq!(
            scraped.samples.first().map(|(_, value, _)| *value),
            Some(0.0),
            "{published_by}"
        );
    }
}

#[test]
fn the_day_last_scraped_is_todays_or_else_yesterdays() {
    let kept = Scratch::new("metrics-latest");
    let now = lemonfiber_fixtures::ports::moment(0);
    let yesterday = now.earlier(DAY).day().unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    let at_ms = super::milliseconds(now.earlier(DAY).time());
    let up = scraping::own(&target(SONARR, SONARR), scraping::UP);
    assert!(
        open.append(&kept, SONARR, yesterday, at_ms, &[(up, 1.0, None)])
            .is_ok()
    );
    assert_eq!(latest(&kept, SONARR, now).last_scrape(), Some(at_ms));
    assert_eq!(latest(&kept, "other", now).last_scrape(), None);
}

#[test]
fn a_target_is_up_where_its_last_scrape_answered_and_names_what_it_misses() {
    let one = target(SONARR, SONARR);
    let mut day = lemonfiber_metrics::day::Day::default();
    let up = scraping::own(&one, scraping::UP);
    let queue = Labels::from([("__name__".to_owned(), "sonarr_queue_total".to_owned())]);
    let _ = day.block(1_000, &[(up.clone(), 1.0, None), (queue, 3.0, None)]);
    let failed = "it failed".to_owned();
    let answered = standing(&one, &day, Some(&failed));
    assert_eq!(answered.state, TargetState::Up);
    assert_eq!(answered.why, None);
    assert!(answered.missing.is_empty());
    assert_eq!(answered.last_scrape, Some(Instant::from_seconds(1)));
    let _ = day.block(31_000, &[(up, 0.0, None)]);
    let down = standing(&one, &day, Some(&failed));
    assert_eq!(down.state, TargetState::Down);
    assert_eq!(down.why, Some(failed));
    assert_eq!(down.missing, vec!["sonarr_queue_total".to_owned()]);
}

#[test]
fn the_pipeline_is_healthy_only_where_every_target_is_up_and_whole_and_fresh_and_its_dashboards_draw()
 {
    let now = Instant::from_seconds(10_000);
    let one = |state, missing: &[&str], last: Option<u64>| MetricsTarget {
        service: SONARR.to_owned(),
        state,
        last_scrape: last.map(Instant::from_seconds),
        why: None,
        missing: missing.iter().map(|name| (*name).to_owned()).collect(),
        dropped: 0,
    };
    let scraped = Targets {
        scraped: vec![target(SONARR, SONARR)],
        ..Targets::default()
    };
    let fresh = Some(10_000 - 60);
    for (targets, listed, writable, whole, expected) in [
        (
            Targets::default(),
            vec![],
            true,
            true,
            MetricsState::Unconfigured,
        ),
        (
            scraped.clone(),
            vec![one(TargetState::Up, &[], fresh)],
            false,
            true,
            MetricsState::UnconfiguredStore,
        ),
        (
            scraped.clone(),
            vec![one(TargetState::Up, &[], Some(10_000 - 61))],
            true,
            true,
            MetricsState::Stale,
        ),
        (
            scraped.clone(),
            vec![one(TargetState::Down, &[], fresh)],
            true,
            true,
            MetricsState::Partial,
        ),
        (
            scraped.clone(),
            vec![one(TargetState::Up, &["gone"], fresh)],
            true,
            true,
            MetricsState::Partial,
        ),
        (
            scraped.clone(),
            vec![one(TargetState::Up, &[], fresh)],
            true,
            false,
            MetricsState::Partial,
        ),
        (
            scraped.clone(),
            vec![one(TargetState::Up, &[], fresh)],
            true,
            true,
            MetricsState::Healthy,
        ),
    ] {
        assert_eq!(state(&targets, &listed, writable, whole, now), expected);
    }
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_is_reported_rather_than_guessed() {
    let nowhere = crate::stack::Source::External(std::path::Path::new("/lemonfiber/no/such/stack"));
    let ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::default()))
        .over(nowhere)
        .build();
    let answer = answered(&ctx, MetricsAction::Show).await;
    assert_eq!(
        answer.err().map(|problem| problem.code),
        Some(crate::error::codes::stack::STACK_UNREADABLE)
    );
}

#[test]
fn a_moment_before_the_epoch_is_a_negative_count_of_milliseconds() {
    let before = std::time::UNIX_EPOCH - std::time::Duration::from_millis(1500);
    assert_eq!(super::milliseconds(before), -1500);
    assert_eq!(
        super::milliseconds(std::time::UNIX_EPOCH + std::time::Duration::from_millis(7)),
        7
    );
}

/// A dashboard is drawn under the address the surface was served at encrypted on the
/// network, its name one path segment, and has no address where the surface has none.
#[test]
fn a_dashboard_is_drawn_at_metrics_and_its_name_under_the_network_address() {
    assert_eq!(
        drawn_at(Some("https://den.local:8443"), "stack").as_deref(),
        Some("https://den.local:8443/metrics/stack")
    );
    assert_eq!(
        drawn_at(Some("https://den.local:8443/"), "a b/c").as_deref(),
        Some("https://den.local:8443/metrics/a%20b%2Fc")
    );
    assert_eq!(drawn_at(None, "stack"), None);
    assert_eq!(drawn_at(Some("not an address"), "stack"), None);
}
