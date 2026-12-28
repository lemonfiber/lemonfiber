//! The metrics store as a renderer reads it: the key minted for it taken first, then a
//! query, or a read of the labels and series held, asked as Prometheus' HTTP API asks one,
//! answered over every target's kept days.

use std::net::IpAddr;

use lemonfiber_metrics::query::served::{self, Bounds};
use lemonfiber_metrics::query::{Answer, Fault, Refused};
use serde::Serialize;

use super::reading::Kept;
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::Octets;

/// The type every answer is written as.
const JSON: &str = "application/json";

/// What a query asks, by the names Prometheus' HTTP API gives its parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parameters {
    /// The query.
    pub query: Option<String>,
    /// When an instant query is asked about.
    pub time: Option<String>,
    /// Where a range query starts.
    pub start: Option<String>,
    /// Where a range query ends.
    pub end: Option<String>,
    /// How far apart a range query's steps are.
    pub step: Option<String>,
    /// The most results answered.
    pub limit: Option<String>,
    /// The series selectors a read of the labels or series is narrowed to, one each
    /// `match[]`.
    pub matches: Vec<String>,
    /// The label whose values are read, as the path names it, percent-decoded.
    pub label: Vec<u8>,
}

/// Which of Prometheus' reads is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    /// An instant query, `/api/v1/query`.
    Instant,
    /// A range query, `/api/v1/query_range`.
    Range,
    /// The label names held, `/api/v1/labels`.
    Labels,
    /// One label's values, `/api/v1/label/<name>/values`.
    LabelValues,
    /// The series held, `/api/v1/series`.
    Series,
}

/// A query the renderer asked, with the key it presented and where it came from.
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    /// The key the renderer presented.
    pub presented: String,
    /// The address it came from, where it came over a socket.
    pub from: Option<IpAddr>,
    /// Which query it asked.
    pub asking: Asking,
    /// What it asked.
    pub parameters: Parameters,
}

impl std::fmt::Debug for Asked {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Asked")
            .field("presented", &"withheld")
            .field("from", &self.from)
            .field("asking", &self.asking)
            .field("parameters", &self.parameters)
            .finish()
    }
}

/// A query's answer as Prometheus' HTTP API writes it: the status it is answered with, and
/// its JSON, a success or a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Queried {
    /// The HTTP status it is answered with.
    pub status: u16,
    /// Its JSON, handed over as it is.
    pub octets: Octets,
}

/// Whether `presented` is the key the renderer was minted, in a time that says nothing of how
/// much of it is right. A digest that cannot be read holds no key.
#[must_use]
pub fn holds(ctx: &Ctx, presented: &str) -> bool {
    super::renderer::holds(ctx, presented)
}

/// What `asked` answers, where its key is the renderer's: a success, or a refusal as
/// Prometheus refuses the query.
///
/// # Errors
///
/// Where the key is not the renderer's, or wrong keys have earned a wait.
pub async fn answered(ctx: &Ctx, asked: Asked) -> Result<Queried, Box<Problem>> {
    super::renderer::admitted(ctx, &asked.presented, asked.from).await?;
    let kept = Kept {
        store: super::store::at(ctx),
    };
    let now_ms = super::milliseconds(ctx.seams.clock.now());
    let stopped = served::replied::<Answer>(&Err(Refused {
        fault: Fault::Execution,
        message: "the query stopped before it was answered".to_owned(),
    }));
    let (status, body) = tokio::task::spawn_blocking(move || {
        evaluated(&kept, asked.asking, &asked.parameters, now_ms)
    })
    .await
    .unwrap_or(stopped);
    Ok(Queried {
        status,
        octets: Octets {
            media_type: JSON,
            bytes: body.into_bytes(),
        },
    })
}

/// What `parameters` ask of `kept`, as the read `asking` names, as Prometheus answers it:
/// the status, and the JSON.
fn evaluated(kept: &Kept, asking: Asking, parameters: &Parameters, now_ms: i64) -> (u16, String) {
    let query = parameters.query.as_deref();
    let limit = parameters.limit.as_deref();
    let start = parameters.start.as_deref();
    let end = parameters.end.as_deref();
    let bounds = Bounds {
        matches: &parameters.matches,
        start,
        end,
        limit,
    };
    match asking {
        Asking::Instant => served::replied(&served::instant(
            kept,
            query,
            parameters.time.as_deref(),
            limit,
            now_ms,
        )),
        Asking::Range => served::replied(&served::range(
            kept,
            query,
            start,
            end,
            parameters.step.as_deref(),
            limit,
        )),
        Asking::Labels => served::replied(&served::labels(kept, &bounds)),
        Asking::LabelValues => {
            served::replied(&served::label_values(kept, &parameters.label, &bounds))
        }
        Asking::Series => served::replied(&served::series(kept, &bounds)),
    }
}
