//! The metrics pipeline, as `lemonfiber metrics` says it.

use lemonfiber_core::model::{MetricsReport, MetricsState, MetricsTarget, TargetState};
use lemonfiber_words::bytes::humanize;

use crate::render::news::moment;
use crate::render::Lines;

/// The metrics pipeline: where it stands, whether the scraper is hosted, each service scraped
/// or unmonitored, and what the store holds.
pub(super) fn metrics(report: &MetricsReport) -> Lines {
    let mut lines = Lines::default();
    if report.rehearsed {
        lines.put("Rehearsal: nothing was scraped or kept.");
    }
    lines.put(format!("Metrics are {}.", state(report.state)));
    if report.state == MetricsState::Unconfigured {
        return lines;
    }
    if !report.hosted {
        lines.put("The scraper is not hosted, so nothing is scraped: run `lemonfiber hosting install metrics`.");
    }
    if report.state == MetricsState::UnconfiguredStore {
        lines.put("The store in lemonfiber's data directory cannot be written: give lemonfiber's user write access to it.");
    }
    for target in &report.targets {
        said(&mut lines, target);
    }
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
                target.service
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
