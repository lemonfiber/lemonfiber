//! The metrics pipeline as the operator reads it.

use schemars::JsonSchema;
use serde::Serialize;

use crate::instant::Instant;

/// Where the metrics pipeline stands, and what a metrics command did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsReport {
    /// Where it stands.
    pub state: MetricsState,
    /// Whether this machine runs the scraper.
    pub hosted: bool,
    /// Each service in the stack, scraped or unmonitored.
    pub targets: Vec<MetricsTarget>,
    /// How many days are kept.
    pub keep_days: u32,
    /// The bytes the store holds.
    pub bytes: u64,
    /// The bytes the store is projected to hold: the bytes a day over the last seven days,
    /// over the days kept.
    pub projected_bytes: u64,
    /// Whether this was a rehearsal: a scrape asked for scrapes nothing.
    pub rehearsed: bool,
}

/// Where the metrics pipeline stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum MetricsState {
    /// No service in the stack declares an exporter, so nothing is scraped.
    Unconfigured,
    /// Every target answered its last scrape and every series it declares is present.
    Healthy,
    /// A target is down or a series it declares is missing; the targets name which.
    Partial,
    /// No sample is newer than two scrape intervals.
    Stale,
    /// The store cannot be written, so nothing scraped is kept.
    UnconfiguredStore,
}

/// One service in the stack, as the metrics pipeline holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsTarget {
    /// The service, by its id.
    pub service: String,
    /// Whether it answered its last scrape, or declares no exporter.
    pub state: TargetState,
    /// When it was last scraped; absent where it never has been or declares no exporter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_scrape: Option<Instant>,
    /// Why its last scrape failed, where it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Each series it declares that its last scrape did not hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// How many series past the most a target keeps its scrapes read today, dropped.
    pub dropped: u64,
}

/// Whether a service answered its last scrape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TargetState {
    /// It answered its last scrape.
    Up,
    /// It did not answer its last scrape, or has never been scraped.
    Down,
    /// It declares no exporter, so nothing scrapes it.
    Unmonitored,
}
