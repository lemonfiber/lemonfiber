//! One scrape of one target, as Prometheus scrapes: its exporter's page read from the port the
//! engine published on loopback, every sample labelled with the target's `job` and `instance`,
//! and beside them `up` and `scrape_duration_seconds`.

use std::collections::BTreeSet;
use std::time::Duration;

use lemonfiber_metrics::exposition;
use lemonfiber_metrics::labels::{Labels, NAME};

use super::targets::Target;
use crate::app::Ctx;
use crate::ports::http::{Method, Request};

/// The most a scrape may take, Prometheus' default `scrape_timeout`.
pub(super) const DEADLINE: Duration = Duration::from_secs(10);

/// The label a sample's target is named by.
const JOB: &str = "job";

/// The label a sample's exporter is named by, where it answers inside the stack.
const INSTANCE: &str = "instance";

/// What a label an exporter set itself is kept under where the target sets one of the same name.
const EXPORTED: &str = "exported_";

/// The series a target's last scrape answered under.
pub(super) const UP: &str = "up";

/// The series how long a target's scrape took is kept under.
pub(super) const DURATION: &str = "scrape_duration_seconds";

/// What one scrape read.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Scraped {
    /// Each sample to keep: `up` and `scrape_duration_seconds` first, then what the page held.
    pub(super) samples: Vec<(Labels, f64, Option<i64>)>,
    /// Why the target did not answer, where it did not.
    pub(super) failed: Option<String>,
    /// Each series the target declares that its page types `counter`, where it answered.
    pub(super) counters: Option<BTreeSet<String>>,
}

/// The labels of `target`'s own series `name`.
pub(super) fn own(target: &Target, name: &str) -> Labels {
    Labels::from([
        (NAME.to_owned(), name.to_owned()),
        (JOB.to_owned(), target.service.clone()),
        (INSTANCE.to_owned(), target.instance()),
    ])
}

/// `target` scraped.
pub(super) async fn scraped(ctx: &Ctx, target: &Target) -> Scraped {
    let began = tokio::time::Instant::now();
    let page = read(ctx, target).await;
    let took = began.elapsed().as_secs_f64();
    let (up, page, failed, counters) = match page {
        Ok(page) => {
            let counters = counted(target, &page.kinds);
            (1.0, page.samples, None, Some(counters))
        }
        Err(why) => (0.0, Vec::new(), Some(why), None),
    };
    let mut samples = vec![
        (own(target, UP), up, None),
        (own(target, DURATION), took, None),
    ];
    samples.extend(
        page.into_iter()
            .map(|sample| (labelled(sample.labels, target), sample.value, sample.at_ms)),
    );
    Scraped {
        samples,
        failed,
        counters,
    }
}

/// Each series `target` declares that `kinds` types `counter`.
fn counted(
    target: &Target,
    kinds: &std::collections::BTreeMap<String, exposition::Kind>,
) -> BTreeSet<String> {
    target
        .metrics
        .series
        .iter()
        .filter(|name| exposition::kind_of(kinds, name) == exposition::Kind::Counter)
        .cloned()
        .collect()
}

/// `target`'s page, or why it could not be read.
async fn read(ctx: &Ctx, target: &Target) -> Result<exposition::Page, String> {
    let port =
        crate::plugin::reaching::published(ctx, &target.published_by, target.metrics.port).await?;
    let request = Request {
        method: Method::Get,
        url: format!(
            "http://{}:{port}{}",
            crate::project::entry::LOOPBACK,
            target.metrics.path
        ),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: Some(DEADLINE),
    };
    let response = ctx
        .seams
        .http
        .send(&request)
        .await
        .map_err(|_| format!("its exporter did not answer at {}", request.url))?;
    if !response.is_success() {
        return Err(format!(
            "its exporter answered {} at {}",
            response.status, request.url
        ));
    }
    exposition::read(&response.body)
        .map_err(|unreadable| format!("its exporter's page could not be read: {unreadable}"))
}

/// `labels` with `target`'s `job` and `instance`, any of the two the exporter set itself kept
/// under `exported_`, as Prometheus keeps them where it does not honour an exporter's labels.
fn labelled(mut labels: Labels, target: &Target) -> Labels {
    for (name, value) in [(JOB, target.service.clone()), (INSTANCE, target.instance())] {
        if let Some(set) = labels.insert(name.to_owned(), value) {
            labels.insert(format!("{EXPORTED}{name}"), set);
        }
    }
    labels
}
