//! The metrics store as a renderer reads it: the key minted for it taken first, then a
//! query asked as Prometheus' HTTP API asks one, evaluated over every target's kept days.

use std::net::IpAddr;

pub use lemonfiber_metrics::query::served::{answered as written, refusal, status};
pub use lemonfiber_metrics::query::{Answer, Fault, Refused};

use lemonfiber_metrics::query::served;

use super::reading::Kept;
use crate::app::Ctx;
use crate::error::Problem;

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
}

/// Which of Prometheus' queries is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    /// An instant query, `/api/v1/query`.
    Instant,
    /// A range query, `/api/v1/query_range`.
    Range,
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

/// Why a query was not answered.
#[derive(Debug)]
pub enum Unanswered {
    /// The key presented is not the renderer's, or wrong keys have earned a wait.
    Key(Box<Problem>),
    /// The query was refused as Prometheus refuses one.
    Query(Refused),
}

/// What `asked` answers, where its key is the renderer's.
///
/// # Errors
///
/// [`Unanswered::Key`] where the key is not the renderer's, and [`Unanswered::Query`]
/// where Prometheus would refuse the query.
pub async fn answered(ctx: &Ctx, asked: Asked) -> Result<Answer, Unanswered> {
    super::renderer::admitted(ctx, &asked.presented, asked.from)
        .await
        .map_err(Unanswered::Key)?;
    let kept = Kept {
        store: super::store::at(ctx),
    };
    let now_ms = super::milliseconds(ctx.seams.clock.now());
    let stopped = Refused {
        fault: Fault::Execution,
        message: "the query stopped before it was answered".to_owned(),
    };
    tokio::task::spawn_blocking(move || evaluated(&kept, asked.asking, &asked.parameters, now_ms))
        .await
        .unwrap_or(Err(stopped))
        .map_err(Unanswered::Query)
}

/// What `parameters` ask of `kept`, as the query `asking` names.
fn evaluated(
    kept: &Kept,
    asking: Asking,
    parameters: &Parameters,
    now_ms: i64,
) -> Result<Answer, Refused> {
    let query = parameters.query.as_deref();
    match asking {
        Asking::Instant => served::instant(kept, query, parameters.time.as_deref(), now_ms),
        Asking::Range => served::range(
            kept,
            query,
            parameters.start.as_deref(),
            parameters.end.as_deref(),
            parameters.step.as_deref(),
        ),
    }
}
