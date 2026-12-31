//! The curated dashboards, generated from the stack's definition: one a service declaring an
//! exporter, named after the service it fronts where it is an adapter, a panel a series it
//! declares, and the `stack` dashboard of every target's own
//! series. Each is written as a file of its own, and a file changed by hand is told apart from
//! one the core wrote by the digest kept of what it wrote.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lemonfiber_ports::digest::sha256;
use lemonfiber_ports::service::{Dashboard, Panel};

use super::scraping::{Declared, Emitted, DURATION, JOB, UP};
use super::targets::Targets;
use crate::error::Diagnose as _;

/// The dashboard of every target's own series.
pub(crate) const STACK: &str = "stack";

/// What the `stack` dashboard is titled.
const STACK_TITLE: &str = "Stack";

/// What a dashboard's file is named after its dashboard.
const DASHBOARD_FILE: &str = "json";

/// The digest of each dashboard as the core last wrote it, kept in the store.
const WRITTEN: &str = "dashboards.json";

/// The window a counter's rate is drawn over.
const RATE_WINDOW: &str = "5m";

/// The seconds a counter's rate is drawn per.
const A_MINUTE: u32 = 60;

/// What the panel of the target's own [`UP`] is titled.
const UP_TITLE: &str = "Answered the last scrape (1 is up, 0 is down)";

/// What the panel of the target's own [`DURATION`] is titled.
const DURATION_TITLE: &str = "Time the last scrape took, in seconds";

/// What begins the name of a series an adapter counts itself, before its service's.
const COUNTED_HERE: &str = "lemonfiber_";

/// What ends the name of a series that counts up.
const TOTAL: &str = "_total";

/// What ends the name of a series measured in a unit, and how a title says it.
const UNITS: [(&str, &str); 2] = [("_seconds", ", in seconds"), ("_bytes", ", in bytes")];

/// How a title says a counter is drawn.
const PER_MINUTE: &str = ", per minute";

/// Every dashboard the stack's `targets` generate, the `stack` dashboard first, each series
/// drawn as what its target `emitted` of it says.
pub(super) fn generated(targets: &Targets, emitted: &BTreeMap<String, Declared>) -> Vec<Dashboard> {
    let mut dashboards = Vec::new();
    if targets.scraped.is_empty() {
        return dashboards;
    }
    dashboards.push(Dashboard {
        name: STACK.to_owned(),
        title: STACK_TITLE.to_owned(),
        panels: [(UP_TITLE, UP), (DURATION_TITLE, DURATION)]
            .into_iter()
            .map(|(title, series)| Panel {
                title: title.to_owned(),
                query: query(series, Some(&Emitted::default())),
            })
            .collect(),
    });
    for target in &targets.scraped {
        if target.drawn_as == STACK {
            continue;
        }
        let emitted = emitted.get(&target.service);
        dashboards.push(Dashboard {
            name: target.drawn_as.clone(),
            title: target.drawn_as.clone(),
            panels: target
                .metrics
                .series
                .iter()
                .map(|series| {
                    let emitted = emitted.and_then(|emitted| emitted.get(series));
                    Panel {
                        title: titled(
                            series,
                            &target.drawn_as,
                            emitted.is_some_and(|emitted| emitted.counter),
                        ),
                        query: query(series, emitted),
                    }
                })
                .collect(),
        });
    }
    dashboards
}

/// The query that draws `series`: a counter as its rate per minute and any other as it is, a
/// line for each value of the labels that tell its lines apart, or of its target where it has
/// one line; as it is stored where nothing was `emitted` of it yet.
fn query(series: &str, emitted: Option<&Emitted>) -> String {
    let Some(Emitted { counter, named }) = emitted else {
        return series.to_owned();
    };
    let by = if named.by.is_empty() {
        JOB.to_owned()
    } else {
        named.by.join(", ")
    };
    if *counter {
        format!("sum by ({by}) (rate({series}[{RATE_WINDOW}])) * {A_MINUTE}")
    } else {
        format!("max by ({by}) ({series})")
    }
}

/// What the panel of `series` is titled on the dashboard of `service`: its name in words,
/// without the service's before it, its unit where its name ends in one, and that it is drawn
/// per minute where it is a `counter`.
fn titled(series: &str, service: &str, counter: bool) -> String {
    let named = series.strip_prefix(COUNTED_HERE).unwrap_or(series);
    let own = format!("{}_", service.replace('-', "_"));
    let named = named.strip_prefix(&own).unwrap_or(named);
    let named = named.strip_suffix(TOTAL).unwrap_or(named);
    let (named, unit) = UNITS
        .iter()
        .find_map(|(ends, said)| Some((named.strip_suffix(*ends)?, *said)))
        .unwrap_or((named, ""));
    let mut letters = named.chars();
    let Some(first) = letters.next() else {
        return series.to_owned();
    };
    let words = letters.as_str().replace('_', " ");
    let rate = if counter { PER_MINUTE } else { "" };
    format!("{}{words}{unit}{rate}", first.to_ascii_uppercase())
}

/// The file `dashboard` is written to in `directory`.
fn file_of(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("{name}.{DASHBOARD_FILE}"))
}

/// `dashboard` as its file holds it.
fn written(dashboard: &Dashboard) -> String {
    let mut text = serde_json::to_string_pretty(dashboard).unwrap_or_default();
    text.push('\n');
    text
}

/// The digest of what each dashboard's file in `directory` holds, by its name, of every file
/// there that is a dashboard's.
fn on_disk(directory: &Path) -> BTreeMap<String, String> {
    lemonfiber_platform::fs::listing(directory)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != DASHBOARD_FILE {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_owned();
            let text = lemonfiber_platform::fs::text(&path).ok()?;
            Some((name, sha256(&text)))
        })
        .collect()
}

/// The dashboards' files as they stand against what the core last wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Standing {
    /// Each dashboard whose file differs from what the core last wrote, or is gone, or that
    /// the core never wrote, by its name.
    pub(super) drifted: Vec<String>,
}

/// Where `generated`'s files in `directory` stand against what the core last wrote, recorded
/// in `store`.
pub(super) fn standing(directory: &Path, store: &Path, generated: &[Dashboard]) -> Standing {
    let wrote: BTreeMap<String, String> = crate::app::record::kept(Some(&store.join(WRITTEN)));
    let found = on_disk(directory);
    let mut drifted: BTreeSet<String> = generated
        .iter()
        .filter(|dashboard| found.get(&dashboard.name) != wrote.get(&dashboard.name))
        .map(|dashboard| dashboard.name.clone())
        .collect();
    drifted.extend(
        found
            .iter()
            .filter(|(name, digest)| wrote.get(*name) != Some(*digest))
            .map(|(name, _)| name.clone()),
    );
    Standing {
        drifted: drifted.into_iter().collect(),
    }
}

/// Write `generated` into `directory`, and take away every file there no dashboard is
/// generated for: every one where `whole`, which puts back what was changed by hand, and
/// otherwise only those still as the core last wrote them, so a hand edit stays to be reported:
/// whether that changed any file.
///
/// # Errors
///
/// Where a file or the record of what was written cannot be written.
pub(super) fn write(
    directory: &Path,
    store: &Path,
    generated: &[Dashboard],
    whole: bool,
) -> Result<bool, Box<crate::error::Problem>> {
    let record = store.join(WRITTEN);
    let wrote: BTreeMap<String, String> = crate::app::record::kept(Some(&record));
    let found = on_disk(directory);
    let untouched = |name: &str| whole || found.get(name) == wrote.get(name);
    let mut kept = BTreeMap::new();
    let mut changed = false;
    for dashboard in generated {
        let text = written(dashboard);
        let digest = sha256(&text);
        if found.get(&dashboard.name) == Some(&digest) || untouched(&dashboard.name) {
            if found.get(&dashboard.name) != Some(&digest) {
                crate::config::store::write(&file_of(directory, &dashboard.name), &text)
                    .map_err(|failure| Box::new(failure.problem()))?;
                changed = true;
            }
            kept.insert(dashboard.name.clone(), digest);
        } else if let Some(digest) = wrote.get(&dashboard.name) {
            kept.insert(dashboard.name.clone(), digest.clone());
        }
    }
    for name in found.keys() {
        if !generated.iter().any(|dashboard| &dashboard.name == name) && untouched(name) {
            changed |= lemonfiber_platform::fs::remove_file(file_of(directory, name)).is_ok();
        }
    }
    crate::app::record::keep(Some(&record), &kept).map(|()| changed)
}
