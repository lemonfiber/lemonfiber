//! The page an adapter is scraped at, for a service whose own metrics would be answered where
//! the household reaches it, or say nothing a household asks.
//!
//! An adapter either passes on the series it names from the upstream's own page
//! ([`passed_on`]) or answers counts it read itself ([`written`]), whose names and labels are
//! its own words and never the upstream's. Where the upstream could not be read there is no
//! page, so what is not known is never answered as nought. The page is answered without the
//! plugin's key, on the port the adapter speaks its contracts on, which no household route
//! is made to.

use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::answered;

/// The path an adapter answers its page at.
pub const PATH: &str = "/metrics";

/// What the page is typed as: Prometheus' text exposition format.
const SORT: &str = "text/plain; version=0.0.4; charset=utf-8";

/// What begins the line saying what a series is, after its `#`.
const HELP: &str = "HELP";

/// What begins the line saying how a series is typed, after its `#`.
const TYPE: &str = "TYPE";

/// How long one reading answers every scrape after it, well inside the core's thirty
/// seconds, so no caller makes the upstream be read more often than this.
const FRESH: Duration = Duration::from_secs(10);

/// The most one reading may take, inside the ten seconds the core gives a scrape.
const WITHIN: Duration = Duration::from_secs(8);

/// The most a page may hold, in bytes.
const MOST: usize = 1024 * 1024;

/// The page as an adapter reads it from its upstream, or none where it could not be read.
pub type Reading =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync>;

/// The route answering `reading` at [`PATH`], for [`crate::Kit::answering`].
pub fn page(reading: Reading) -> Router {
    routed(reading, FRESH, WITHIN)
}

/// The route answering `reading`, each reading kept for `fresh` and given up after `within`.
fn routed(reading: Reading, fresh: Duration, within: Duration) -> Router {
    Router::new()
        .route(PATH, get(scraped))
        .with_state(Arc::new(Exporter {
            reading,
            fresh,
            within,
            last: Mutex::new(None),
        }))
}

/// The page and its last reading.
struct Exporter {
    reading: Reading,
    fresh: Duration,
    within: Duration,
    last: Mutex<Option<(Instant, Option<String>)>>,
}

impl Exporter {
    /// The last reading where it is still fresh, and a new one otherwise, one at a time.
    async fn read(&self) -> Option<String> {
        let mut last = self.last.lock().await;
        if let Some((_, page)) = last.as_ref().filter(|(at, _)| at.elapsed() < self.fresh) {
            return page.clone();
        }
        let page = tokio::time::timeout(self.within, (self.reading)())
            .await
            .ok()
            .flatten()
            .filter(|page| !page.is_empty() && page.len() <= MOST);
        *last = Some((Instant::now(), page.clone()));
        page
    }
}

/// The page, or 503 and no page where the upstream could not be read.
async fn scraped(State(exporter): State<Arc<Exporter>>) -> Response {
    match exporter.read().await {
        Some(page) => answered(StatusCode::OK, Some(SORT), page.into_bytes()),
        None => answered(StatusCode::SERVICE_UNAVAILABLE, None, Vec::new()),
    }
}

/// The lines of `page` that are of one of `series`, each named exactly: its samples and what
/// `HELP` and `TYPE` say of it. None where the page holds no sample of any of them.
#[must_use]
pub fn passed_on(page: &str, series: &[&str]) -> Option<String> {
    let mut passed = String::new();
    let mut sampled = false;
    for line in page.lines() {
        let (name, sample) = named(line);
        if series.contains(&name) {
            passed.push_str(line);
            passed.push('\n');
            sampled |= sample;
        }
    }
    sampled.then_some(passed)
}

/// The series `line` is of, and whether it is a sample of it; no name where the line is of
/// none.
fn named(line: &str) -> (&str, bool) {
    if let Some(comment) = line.strip_prefix('#') {
        let mut words = comment.split_ascii_whitespace();
        return match words.next() {
            Some(HELP | TYPE) => (words.next().unwrap_or_default(), false),
            _ => ("", false),
        };
    }
    let name = line
        .split(|letter: char| letter == '{' || letter.is_ascii_whitespace())
        .next()
        .unwrap_or_default();
    (name, true)
}

/// Counts an adapter read itself, each told from the others by one label. Every word of it
/// is written in the adapter, so nothing the upstream says can be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    /// The series.
    pub name: &'static str,
    /// What it counts, in one line.
    pub help: &'static str,
    /// The label telling its samples apart.
    pub label: &'static str,
    /// Each sample, by its label's value.
    pub samples: Vec<(&'static str, u64)>,
}

/// `series` as a page, each a gauge, leaving out one with no sample; none where no series
/// has one.
#[must_use]
pub fn written(series: &[Counts]) -> Option<String> {
    let mut page = String::new();
    for Counts {
        name,
        help,
        label,
        samples,
    } in series.iter().filter(|counts| !counts.samples.is_empty())
    {
        let _ = writeln!(page, "# {HELP} {name} {help}\n# {TYPE} {name} gauge");
        for (value, count) in samples {
            let _ = writeln!(page, "{name}{{{label}=\"{value}\"}} {count}");
        }
    }
    (!page.is_empty()).then_some(page)
}

#[cfg(test)]
mod tests;
