//! The metrics pipeline, as `lemonfiber metrics` says it.

use lemonfiber_core::model::{
    MetricsDashboard, MetricsDashboardStanding, MetricsRenderer, MetricsReport, MetricsState,
    MetricsTarget, TargetState,
};
use lemonfiber_platform::shell::word;
use lemonfiber_words::bytes::humanize;

use super::proved_by;
use crate::render::news::moment;
use crate::render::Lines;

/// What the pipeline's proof is called where its lines say it.
const PROOF: &str = "Its proof";

/// The metrics pipeline: where it stands, its proof, whether the scraper is hosted, each
/// service scraped or unmonitored, each dashboard and the renderer, and what the store holds.
pub(super) fn metrics(report: &MetricsReport) -> Lines {
    let mut lines = Lines::default();
    if report.rehearsed {
        lines.put("Rehearsal: nothing was scraped or kept.");
    }
    lines.put(format!("Metrics are {}.", state(report.state)));
    if report.state == MetricsState::Unconfigured {
        return lines;
    }
    proved_by(&mut lines, PROOF, &report.proof);
    if !report.hosted {
        lines.put("The scraper is not hosted, so nothing is scraped: run `lemonfiber hosting install metrics`.");
    }
    if report.state == MetricsState::UnconfiguredStore {
        lines.put("The store in lemonfiber's data directory cannot be written: give lemonfiber's user write access to it.");
    }
    for target in &report.targets {
        said(&mut lines, target);
    }
    for dashboard in &report.dashboards {
        drawn(&mut lines, dashboard);
    }
    if let Some(why) = &report.unaddressed {
        lines.put(format!("  {why}"));
    }
    rendered(&mut lines, report.renderer.as_ref());
    lines.put(format!(
        "The store holds {}, and {} over the {} days kept at the last seven days' rate.",
        humanize(report.bytes),
        humanize(report.projected_bytes),
        report.keep_days
    ));
    lines
}

/// One service's line, and what to do where it is down or misses a series.
fn said(lines: &mut Lines, target: &MetricsTarget) {
    let scraped = target.last_scrape.map_or_else(
        || "never scraped".to_owned(),
        |at| format!("last scraped {}", moment(at.seconds())),
    );
    match target.state {
        TargetState::Unmonitored => lines.put(format!(
            "  {}: unmonitored, it declares no exporter",
            target.service
        )),
        TargetState::Up => lines.put(format!("  {}: up, {scraped}", target.service)),
        TargetState::Down => {
            lines.put(format!("  {}: down, {scraped}", target.service));
            if let Some(why) = &target.why {
                lines.put(format!("    {why}"));
            }
            lines.put(format!(
                "    check it runs with `lemonfiber ps` and read `lemonfiber logs {}`",
                word(&target.service)
            ));
        }
    }
    if !target.missing.is_empty() {
        lines.put(format!(
            "    missing {}: its exporter no longer emits what it declares, so update its declared series or the exporter",
            target.missing.join(", ")
        ));
    }
    if target.dropped > 0 {
        lines.put(format!(
            "    {} series past the most a target keeps were dropped today",
            target.dropped
        ));
    }
}

/// One dashboard's line, each panel that draws nothing, what to do where it was changed by
/// hand, and where another device opens it.
fn drawn(lines: &mut Lines, dashboard: &MetricsDashboardStanding) {
    lines.put(format!(
        "  dashboard {}: {}",
        dashboard.name, dashboard.title
    ));
    if !dashboard.empty.is_empty() {
        lines.put(format!(
            "    drawing nothing: {}",
            dashboard.empty.join(", ")
        ));
    }
    if dashboard.drifted {
        lines.put(
            "    changed by hand, and kept as it is: `lemonfiber metrics regenerate` writes it again",
        );
    }
    if let Some(address) = &dashboard.address {
        lines.put(format!("    opens at {address}"));
    }
}

/// The renderer's line, and each dashboard it holds that is not as generated.
fn rendered(lines: &mut Lines, renderer: Option<&MetricsRenderer>) {
    let Some(renderer) = renderer else {
        lines.put("No renderer draws the dashboards: install one that renders metrics.");
        return;
    };
    lines.put(format!("  {} draws the dashboards", renderer.service));
    if !renderer.drifted.is_empty() {
        lines.put(format!(
            "    holding {} not as generated: `lemonfiber metrics regenerate` hands them to it again",
            renderer.drifted.join(", ")
        ));
    }
}

/// One dashboard drawn: each panel with how many series it draws and the latest value of
/// each, or why it draws nothing.
pub(super) fn dashboard(drawn: &MetricsDashboard) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "{} over the last {} seconds, a point every {} seconds.",
        drawn.title, drawn.range, drawn.step
    ));
    for panel in &drawn.panels {
        lines.put(format!("  {}: {}", panel.title, panel.query));
        if let Some(why) = &panel.why {
            lines.put(format!("    {why}"));
        } else if panel.series.is_empty() {
            lines.put("    draws nothing");
        }
        for series in &panel.series {
            let labels = series
                .labels
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join(", ");
            if let Some(last) = series.points.last() {
                lines.put(format!(
                    "    {{{labels}}} {} at {}",
                    last.value,
                    moment(last.at)
                ));
            }
        }
    }
    lines
}

/// Where the pipeline stands, in words.
const fn state(state: MetricsState) -> &'static str {
    match state {
        MetricsState::Unconfigured => "not scraped: no service in this stack declares an exporter",
        MetricsState::Healthy => "healthy",
        MetricsState::Partial => "partial",
        MetricsState::Stale => "stale: no sample is newer than two scrape intervals",
        MetricsState::UnconfiguredStore => "scraped but not kept",
    }
}
