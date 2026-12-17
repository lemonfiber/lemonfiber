//! Where a renderer reads the metrics store, as Prometheus' HTTP API answers a datasource.
//!
//! **Open without a session, and taken only with a key.** The renderer holds no session and
//! no key to this surface: it holds the one key the core minted for it when it provisioned
//! it, and presents that as its bearer token. Its datasource is pointed at [`QUERY`] and asks
//! the instant and range queries beneath it, which answer nothing else.

use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use lemonfiber_core::app::admitting::Arrived;
use lemonfiber_core::metrics_query::{
    answered, refusal, status, written, Asked, Asking, Parameters, Unanswered,
};

use crate::notify_events::BEARER;
use crate::read::went_wrong;
use crate::refusal::Refusal;
use crate::router::Serving;
use crate::routing::Serves;

/// Where a renderer's datasource is pointed.
pub const QUERY: &str = "/api/metrics/query";

/// Prometheus' instant query, beneath [`QUERY`].
pub const INSTANT: &str = "/api/metrics/query/api/v1/query";

/// Prometheus' range query, beneath [`QUERY`].
pub const RANGE: &str = "/api/metrics/query/api/v1/query_range";

/// The type every answer is written as.
const JSON: &str = "application/json";

/// The routes, each answering with Prometheus' JSON.
#[must_use]
pub fn routes() -> Serves<Serving> {
    Serves::new()
        .get(INSTANT, instant, &[])
        .get(RANGE, range, &[])
}

/// An instant query.
async fn instant(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    asked(
        &serving,
        arrived,
        &headers,
        query.as_deref(),
        Asking::Instant,
    )
    .await
}

/// A range query.
async fn range(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    asked(&serving, arrived, &headers, query.as_deref(), Asking::Range).await
}

/// What `asking` answers with the parameters `query` carries, where it came with the
/// renderer's key over a connection that may carry one.
async fn asked(
    serving: &Serving,
    arrived: Option<Extension<Arrived>>,
    headers: &HeaderMap,
    query: Option<&str>,
    asking: Asking,
) -> Response {
    let Some(Extension(arrived)) = arrived.filter(|Extension(arrived)| arrived.may_carry_a_key())
    else {
        return Refusal::KeyInTheClear.answered();
    };
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix(BEARER))
        .unwrap_or_default();
    let pairs: Vec<(String, String)> = form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .into_owned()
        .collect();
    let first = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    let asked = Asked {
        presented: presented.to_owned(),
        from: Some(arrived.from),
        asking,
        parameters: Parameters {
            query: first("query"),
            time: first("time"),
            start: first("start"),
            end: first("end"),
            step: first("step"),
        },
    };
    match answered(&serving.ctx, asked).await {
        Ok(answer) => json(StatusCode::OK, written(&answer)),
        Err(Unanswered::Key(problem)) => went_wrong(&problem),
        Err(Unanswered::Query(refused)) => json(
            StatusCode::from_u16(status(refused.fault)).unwrap_or(StatusCode::BAD_REQUEST),
            refusal(&refused),
        ),
    }
}

/// `body` as JSON, answered with `status`.
fn json(status: StatusCode, body: String) -> Response {
    (status, [(header::CONTENT_TYPE, JSON)], body).into_response()
}
