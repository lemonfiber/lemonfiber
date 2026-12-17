//! The exporter a service is scraped through: where it answers inside the stack, and each
//! series it is expected to emit, which the proof of the metrics pipeline holds it to.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The field a service declares it in.
pub(super) const FIELD: &str = "metrics";

/// The exporter a service is scraped through.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceMetrics")]
pub struct Metrics {
    /// The port its exporter answers on inside the stack.
    pub port: u16,
    /// The path its exporter answers at, from `/`.
    pub path: String,
    /// Each series it is expected to emit.
    pub series: Vec<String>,
}

/// Whether `name` is a series name a query names bare: a letter, `_` or `:`, then
/// letters, digits, `_` and `:`.
#[must_use]
pub fn is_series_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == ':')
        && chars.all(|rest| rest.is_ascii_alphanumeric() || rest == '_' || rest == ':')
}

/// Each way `metrics` names no exporter to scrape, as the part of the field it names and
/// what.
pub(super) fn unmetered(metrics: &Metrics) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    if metrics.port == 0 {
        found.push((".port", "0 is no port an exporter answers on".to_owned()));
    }
    if !metrics.path.starts_with('/') || metrics.path.chars().any(char::is_whitespace) {
        found.push((
            ".path",
            format!(
                "{} is no path an exporter answers at: it starts with / and holds no space",
                metrics.path
            ),
        ));
    }
    if metrics.series.is_empty() {
        found.push((
            ".series",
            "names no series, and the proof holds an exporter to the series it declares".to_owned(),
        ));
    }
    let mut seen = BTreeSet::new();
    for name in &metrics.series {
        if !is_series_name(name) {
            found.push((
                ".series",
                format!(
                    "{name} is no series name: a letter, _ or : first, then letters, digits, _ \
                     and :"
                ),
            ));
        } else if !seen.insert(name.as_str()) {
            found.push((".series", format!("names {name} twice")));
        }
    }
    found
}
