//! The metrics pipeline as the operator reads it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use super::Proof;
use crate::instant::Instant;

/// Where the metrics pipeline stands, and what a metrics command did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsReport {
    /// Where it stands.
    pub state: MetricsState,
    /// Whether the pipeline works, as its last proof found.
    pub proof: Proof,
    /// Whether this machine runs the scraper.
    pub hosted: bool,
    /// Each service in the stack, scraped or unmonitored.
    pub targets: Vec<MetricsTarget>,
    /// Each dashboard generated from the stack.
    pub dashboards: Vec<MetricsDashboardStanding>,
    /// The renderer, where one is settled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer: Option<MetricsRenderer>,
    /// How many days are kept.
    pub keep_days: u32,
    /// The bytes the store holds.
    pub bytes: u64,
    /// The bytes the store is projected to hold: the bytes a day over the last seven days,
    /// over the days kept.
    pub projected_bytes: u64,
    /// Whether this was a rehearsal: a scrape asked for scrapes nothing.
    pub rehearsed: bool,
    /// Why no dashboard carries an address, and how to serve the web surface so each does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unaddressed: Option<String>,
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

/// One dashboard generated from the stack, as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsDashboardStanding {
    /// What it is named by.
    pub name: String,
    /// What it is titled.
    pub title: String,
    /// Each of its panels that draws nothing from the store, by its title.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub empty: Vec<String>,
    /// Whether its file was changed by hand, or is gone, since it was last written.
    pub drifted: bool,
    /// Where the web surface draws it, opened as it is: the address pairing material
    /// carries, then `/metrics/<name>`. Absent where the surface has not been served
    /// encrypted on the household network.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

/// The renderer settled in the stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsRenderer {
    /// The plugin filling `metrics.render`, by its id.
    pub service: String,
    /// Each dashboard it held outside the generated ones, changed from them, or did not hold,
    /// as its last proof found, by its name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drifted: Vec<String>,
}

/// One dashboard, its panels drawn over a range for the web surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsDashboard {
    /// What it is named by.
    pub name: String,
    /// What it is titled.
    pub title: String,
    /// The whole seconds it is drawn over, ending now.
    pub range: u64,
    /// The whole seconds between its points.
    pub step: u64,
    /// Its panels, in order.
    pub panels: Vec<MetricsPanel>,
}

/// One panel of a dashboard, drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsPanel {
    /// What it is titled.
    pub title: String,
    /// The query it draws.
    pub query: String,
    /// Each series it draws.
    pub series: Vec<MetricsSeries>,
    /// Why it draws nothing, where its query was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// One series a panel draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MetricsSeries {
    /// Its labels.
    pub labels: BTreeMap<String, String>,
    /// Its points, oldest first; a value that is not a finite number is not drawn.
    pub points: Vec<MetricsPoint>,
}

/// One point of a series.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct MetricsPoint {
    /// When, in whole Unix seconds.
    pub at: u64,
    /// Its value, always finite.
    pub value: f64,
}

impl Eq for MetricsPoint {}
