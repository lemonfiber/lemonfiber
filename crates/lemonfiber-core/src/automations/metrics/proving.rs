//! The proof of the metrics pipeline: every target answered its last scrape, every series it
//! declares is in the store, every panel draws something from it, and a renderer, where one is
//! settled, holds the generated dashboards and nothing else.

use std::collections::BTreeMap;

use lemonfiber_ports::service::Dashboard;
use lunarlight_promql::{Limits, Query, Value};
use serde::{Deserialize, Serialize};

use super::reading::Answering;
use crate::automations::kept::{Came, Proved};
use crate::model::{MetricsTarget, TargetState};

/// What the proof is said to run against.
pub(super) const AGAINST: &str = "the metrics store and the dashboards generated from the \
                                  stack, without asking a renderer whether the numbers reach it";

/// The proof as the store keeps it: when it ran, what it came to, and what the renderer held
/// that has drifted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kept {
    /// When it ran, in whole Unix seconds.
    pub(super) checked: u64,
    /// What it came to.
    pub(super) came_to: Came,
    /// Each dashboard the renderer holds outside the generated ones, changed from them, or
    /// does not hold, by its name.
    #[serde(default)]
    pub(super) renderer_drifted: Vec<String>,
}

impl Kept {
    /// The proof as every automation's read carries it.
    pub(super) fn proof(kept: Option<&Self>) -> crate::model::Proof {
        let proved = kept.map(|kept| Proved {
            checked: kept.checked,
            came_to: kept.came_to.clone(),
        });
        crate::automations::kept::proof(proved.as_ref(), AGAINST)
    }
}

/// Each panel of `dashboards` that draws nothing from the store at `now_ms`, by its
/// dashboard's name.
pub(super) async fn empty_panels(
    engine: &Answering,
    dashboards: &[Dashboard],
    now_ms: i64,
) -> BTreeMap<String, Vec<String>> {
    let mut empty: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for dashboard in dashboards {
        for panel in &dashboard.panels {
            if !draws(engine, &panel.query, now_ms).await {
                empty
                    .entry(dashboard.name.clone())
                    .or_default()
                    .push(panel.title.clone());
            }
        }
    }
    empty
}

/// Whether `query` draws something from the store at `now_ms`.
async fn draws(engine: &Answering, query: &str, now_ms: i64) -> bool {
    let Ok(query) = Query::parse(query, Limits::new()) else {
        return false;
    };
    Box::pin(engine.instant(&query, now_ms))
        .await
        .is_ok_and(|answer| match answer.value {
            Value::Vector(samples) => !samples.is_empty(),
            Value::Matrix(series) => !series.is_empty(),
            _ => true,
        })
}

/// Each dashboard `held` holds that is not one of `generated` as it is, and each of
/// `generated` it does not hold, by its name.
pub(super) fn drifted(held: &[Dashboard], generated: &[Dashboard]) -> Vec<String> {
    let mut drifted: Vec<String> = held
        .iter()
        .filter(|one| !generated.contains(one))
        .map(|one| one.name.clone())
        .chain(
            generated
                .iter()
                .filter(|one| !held.iter().any(|other| other.name == one.name))
                .map(|one| one.name.clone()),
        )
        .collect();
    drifted.sort();
    drifted.dedup();
    drifted
}

/// What the renderer was found to hold, where one is settled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Rendered {
    /// No renderer is settled.
    Unsettled,
    /// It answered with what it holds; each dashboard that has drifted, by its name.
    Held(Vec<String>),
    /// It could not be asked, and why.
    Unasked(String),
}

/// What the proof comes to, from `targets` as their last scrapes left them, the panels that
/// draw nothing, and what the renderer holds.
pub(super) fn came_to(
    targets: &[MetricsTarget],
    empty: &BTreeMap<String, Vec<String>>,
    rendered: &Rendered,
) -> Came {
    let mut why = Vec::new();
    for target in targets {
        if target.state == TargetState::Down {
            why.push(format!("{} did not answer its last scrape", target.service));
        }
        for series in &target.missing {
            why.push(format!("{} emits no {series}", target.service));
        }
    }
    for (dashboard, panels) in empty {
        for panel in panels {
            why.push(format!(
                "the {panel} panel of the {dashboard} dashboard draws nothing"
            ));
        }
    }
    match rendered {
        Rendered::Unsettled => {}
        Rendered::Held(drifted) => why.extend(
            drifted
                .iter()
                .map(|name| format!("the renderer's {name} dashboard is not the one generated")),
        ),
        Rendered::Unasked(reason) => why.push(format!("the renderer could not be asked: {reason}")),
    }
    if why.is_empty() {
        Came::Working
    } else {
        Came::Unproven {
            why: why.join("; "),
        }
    }
}
