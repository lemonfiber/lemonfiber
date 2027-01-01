//! One scrape of one target, as Prometheus scrapes: its exporter's page read from the port the
//! engine published on loopback, every sample labelled with the target's `job` and `instance`,
//! and beside them `up` and `scrape_duration_seconds`.

use std::collections::BTreeMap;
use std::time::Duration;

use lemonfiber_metrics::exposition;
use lunarlight_promql::{Labels, NAME};
use serde::{Deserialize, Serialize};

use super::lines::Named;
use super::targets::Target;
use crate::app::Ctx;
use crate::ports::http::{Method, Request};

/// The most a scrape may take, Prometheus' default `scrape_timeout`.
pub(super) const DEADLINE: Duration = Duration::from_secs(10);

/// The label a sample's target is named by.
pub(super) const JOB: &str = "job";

/// The label a sample's exporter is named by, where it answers inside the stack.
pub(super) const INSTANCE: &str = "instance";

/// What a label an exporter set itself is kept under where the target sets one of the same name.
const EXPORTED: &str = "exported_";

/// The series a target's last scrape answered under.
pub(super) const UP: &str = "up";

/// The series how long a target's scrape took is kept under.
pub(super) const DURATION: &str = "scrape_duration_seconds";

/// What a page says of one series its target declares.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Emitted {
    /// Whether it is typed `counter`.
    pub(super) counter: bool,
    /// What its lines are named by.
    pub(super) named: Named,
}

/// What a page says of every series its target declares, by the series' name.
pub(super) type Declared = BTreeMap<String, Emitted>;

/// What one scrape read.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Scraped {
    /// Each sample to keep: `up` and `scrape_duration_seconds` first, then what the page held.
    pub(super) samples: Vec<(Labels, f64, Option<i64>)>,
    /// Why the target did not answer, where it did not.
    pub(super) failed: Option<String>,
    /// What its page says of each series it declares, where it answered.
    pub(super) emitted: Option<Declared>,
}

/// The labels of `target`'s own series `name`.
pub(super) fn own(target: &Target, name: &str) -> Labels {
    Labels::new([
        (NAME, name),
        (JOB, target.service.as_str()),
        (INSTANCE, target.instance().as_str()),
    ])
}

/// `target` scraped, the lines of each series it declares named as they were `before` where
/// that still tells them apart.
pub(super) async fn scraped(ctx: &Ctx, target: &Target, before: Option<&Declared>) -> Scraped {
    let began = tokio::time::Instant::now();
    let page = read(ctx, target).await;
    let took = began.elapsed().as_secs_f64();
    let (up, read, failed, emitted) = match page {
        Ok(page) => {
            let read: Vec<_> = page
                .samples
                .into_iter()
                .map(|sample| (labelled(&sample.labels, target), sample.value, sample.at_ms))
                .collect();
            let emitted = declared(target, &page.kinds, &read, before);
            (1.0, read, None, Some(emitted))
        }
        Err(why) => (0.0, Vec::new(), Some(why), None),
    };
    let mut samples = vec![
        (own(target, UP), up, None),
        (own(target, DURATION), took, None),
    ];
    samples.extend(read);
    Scraped {
        samples,
        failed,
        emitted,
    }
}

/// What the page typed as `kinds` and `read` as samples says of each series `target` declares,
/// its lines named as they were `before` where that still tells them apart.
fn declared(
    target: &Target,
    kinds: &BTreeMap<String, exposition::Kind>,
    read: &[(Labels, f64, Option<i64>)],
    before: Option<&Declared>,
) -> Declared {
    target
        .metrics
        .series
        .iter()
        .map(|series| {
            let lines: Vec<&Labels> = read
                .iter()
                .map(|(labels, _, _)| labels)
                .filter(|labels| labels.metric() == series)
                .collect();
            let named = before.and_then(|before| before.get(series)).map_or_else(
                || Named::default().onto(&lines),
                |before| before.named.onto(&lines),
            );
            let emitted = Emitted {
                counter: exposition::kind_of(kinds, series) == exposition::Kind::Counter,
                named,
            };
            (series.clone(), emitted)
        })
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
fn labelled(labels: &Labels, target: &Target) -> Labels {
    let instance = target.instance();
    let set = labels.iter().map(|(name, value)| {
        let kept = if [JOB, INSTANCE].contains(&name) {
            format!("{EXPORTED}{name}")
        } else {
            name.to_owned()
        };
        (kept, value)
    });
    Labels::new(set.chain([
        (JOB.to_owned(), target.service.as_str()),
        (INSTANCE.to_owned(), instance.as_str()),
    ]))
}
