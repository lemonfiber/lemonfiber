//! One dashboard drawn for the web surface: each panel's query evaluated over the store from a
//! range ago to now, at most [`MOST_POINTS`] points a series, on the core's one clock.

use lemonfiber_ports::service::Panel;
use lunarlight_promql::{Limits, Query, Series, Value};

use super::reading::{Answering, apart, engine};
use crate::app::Ctx;
use crate::error::Problem;
use crate::error::codes::metrics::{NO_SUCH_DASHBOARD, NO_SUCH_RANGE};
use crate::model::{MetricsDashboard, MetricsPanel, MetricsPoint, MetricsSeries};

/// The range a dashboard is drawn over where none is asked for, in whole seconds.
pub(super) const A_DAY: u64 = 86_400;

/// The shortest range a dashboard is drawn over, in whole seconds.
pub(super) const SHORTEST: u64 = 300;

/// The most points a series is drawn with.
pub(super) const MOST_POINTS: u64 = 500;

/// What a dashboard is said to be in a refusal.
const AUTOMATION: &str = "the metrics pipeline";

/// The dashboard `name` drawn over `range`, written as whole seconds, ending now: a day where
/// none is given.
///
/// # Errors
///
/// [`NO_SUCH_DASHBOARD`] where no generated dashboard has that name, [`NO_SUCH_RANGE`] where
/// the range is under five minutes or over the days kept, and where the stack or the record of
/// what is installed cannot be read.
pub(super) async fn drawn(
    ctx: &Ctx,
    name: &str,
    range: Option<&str>,
) -> Result<MetricsDashboard, Box<Problem>> {
    let generated = super::generated(ctx).await?;
    let dashboard = generated
        .into_iter()
        .find(|dashboard| dashboard.name == name)
        .ok_or_else(|| {
            crate::automations::refused(NO_SUCH_DASHBOARD, AUTOMATION, unnamed(ctx, name))
        })?;
    let kept = u64::from(crate::settings::metrics_keep_days(ctx)) * A_DAY;
    let range = match range {
        None => A_DAY,
        Some(written) => written
            .parse::<u64>()
            .ok()
            .filter(|range| (SHORTEST..=kept).contains(range))
            .ok_or_else(|| {
                crate::automations::refused(
                    NO_SUCH_RANGE,
                    AUTOMATION,
                    format!(
                        "{written} is not a whole number of seconds from {SHORTEST} to {kept}, \
                         the seconds in the days kept"
                    ),
                )
            })?,
    };
    let step = range.div_ceil(MOST_POINTS - 1);
    let end = u64::try_from(super::milliseconds(ctx.seams.clock.now()) / 1000).unwrap_or(0);
    let start = end.saturating_sub(range / step * step);
    let engine = engine(ctx);
    let declared = dashboard.panels;
    let panels = apart(async move {
        let mut panels = Vec::with_capacity(declared.len());
        for panel in &declared {
            panels.push(panel_drawn(&engine, panel, start, end, step).await);
        }
        panels
    })
    .await;
    Ok(MetricsDashboard {
        name: dashboard.name,
        title: dashboard.title,
        range,
        step,
        panels,
    })
}

/// Why no dashboard is drawn as `name`: the service it would be drawn for is not in the
/// stack here, or none is named so.
fn unnamed(ctx: &Ctx, name: &str) -> String {
    let declared = super::targets::every(ctx)
        .is_ok_and(|every| every.scraped.iter().any(|target| target.drawn_as == name));
    if declared {
        format!("{name} has not been started here, so nothing is measured of it")
    } else {
        format!("no dashboard is named {name}")
    }
}

/// `panel` drawn from `start` to `end`, a point every `step`, all in whole seconds.
pub(super) async fn panel_drawn(
    engine: &Answering,
    panel: &Panel,
    start: u64,
    end: u64,
    step: u64,
) -> MetricsPanel {
    let millis = |seconds: u64| i64::try_from(seconds.saturating_mul(1000)).unwrap_or(i64::MAX);
    let answered = match Query::parse(&panel.query, Limits::new()) {
        Ok(query) => Box::pin(engine.range(&query, millis(start), millis(end), millis(step))).await,
        Err(refused) => Err(refused),
    };
    let (series, why) = match answered.map(|answer| answer.value) {
        Ok(Value::Matrix(series)) => (series.iter().map(drawn_line).collect(), None),
        other => (Vec::new(), other.err().map(|refused| refused.to_string())),
    };
    MetricsPanel {
        title: panel.title.clone(),
        query: panel.query.clone(),
        series,
        why,
    }
}

/// `series` as a line of a panel, its samples that are finite numbers alone.
fn drawn_line(series: &Series) -> MetricsSeries {
    MetricsSeries {
        labels: series
            .labels
            .iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        points: series
            .samples
            .iter()
            .filter(|sample| sample.value.is_finite())
            .map(|sample| MetricsPoint {
                at: u64::try_from(sample.at / 1000).unwrap_or(0),
                value: sample.value,
            })
            .collect(),
    }
}
