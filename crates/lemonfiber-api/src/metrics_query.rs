//! Where a renderer reads the metrics store, as Prometheus' HTTP API answers a datasource.
//!
//! **Open without a session, and taken only with a key.** The renderer holds no session and
//! no key to this surface: it holds the one key the core minted for it when it provisioned
//! it, and presents that as its bearer token. Its datasource is pointed at [`QUERY`] and asks
//! the instant and range queries, and the reads of the labels and series held, beneath it,
//! which answer nothing else.

use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use lemonfiber_core::app::admitting::Arrived;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Surfacing};
use lemonfiber_core::metrics_query::{Asked, Asking, Parameters};

use crate::notify_events::BEARER;
use crate::read::went_wrong;
use crate::refusal::Refusal;
use crate::routing::{Commanding, Serves};

/// Where a renderer's datasource is pointed.
pub const QUERY: &str = "/api/metrics/query";

/// Prometheus' instant query, beneath [`QUERY`].
pub const INSTANT: &str = "/api/metrics/query/api/v1/query";

/// Prometheus' range query, beneath [`QUERY`].
pub const RANGE: &str = "/api/metrics/query/api/v1/query_range";

/// Prometheus' read of the label names held, beneath [`QUERY`].
pub const LABELS: &str = "/api/metrics/query/api/v1/labels";

/// Prometheus' read of one label's values, beneath [`QUERY`].
pub const LABEL_VALUES: &str = "/api/metrics/query/api/v1/label/{name}/values";

/// Prometheus' read of the series held, beneath [`QUERY`].
pub const SERIES: &str = "/api/metrics/query/api/v1/series";

/// The parameter each series selector a read is narrowed to is given as.
const MATCH: &str = "match[]";

/// What the path of [`LABEL_VALUES`] holds before the label's name.
const BEFORE_NAME: &str = "/api/metrics/query/api/v1/label/";

/// What the path of [`LABEL_VALUES`] holds after the label's name.
const AFTER_NAME: &str = "/values";

/// The paths [`LABEL_VALUES`] does not name a label in.
const NAMED: [&str; 4] = [INSTANT, RANGE, LABELS, SERIES];

/// Whether `path` is one of the doors a renderer reads the metrics store at: one of the
/// routes below, with a label's name, of one segment, where [`LABEL_VALUES`] takes one.
#[must_use]
pub fn reads_the_store(path: &str) -> bool {
    NAMED.contains(&path) || named(path).is_some_and(|name| !name.is_empty() && !name.contains('/'))
}

/// The label's name in a path of [`LABEL_VALUES`], as it was sent.
fn named(path: &str) -> Option<&str> {
    path.strip_prefix(BEFORE_NAME)
        .and_then(|rest| rest.strip_suffix(AFTER_NAME))
}

/// The routes, each answering with Prometheus' JSON.
#[must_use]
pub fn routes<S: Commanding>() -> Serves<S> {
    Serves::new()
        .get(INSTANT, instant::<S>, &[])
        .get(RANGE, range::<S>, &[])
        .get(LABELS, labels::<S>, &[])
        .get(LABEL_VALUES, label_values::<S>, &[])
        .get(SERIES, series::<S>, &[])
}

/// An instant query.
async fn instant<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    asked(
        serving.ctx(),
        arrived,
        &headers,
        query.as_deref(),
        Asking::Instant,
        Vec::new(),
    )
    .await
}

/// A range query.
async fn range<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    asked(
        serving.ctx(),
        arrived,
        &headers,
        query.as_deref(),
        Asking::Range,
        Vec::new(),
    )
    .await
}

/// A read of the label names held.
async fn labels<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    asked(
        serving.ctx(),
        arrived,
        &headers,
        query.as_deref(),
        Asking::Labels,
        Vec::new(),
    )
    .await
}

/// A read of one label's values, the label named by the path as the bytes it was sent as.
async fn label_values<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let label = named(uri.path())
        .map(|name| percent_encoding::percent_decode_str(name).collect())
        .unwrap_or_default();
    asked(
        serving.ctx(),
        arrived,
        &headers,
        uri.query(),
        Asking::LabelValues,
        label,
    )
    .await
}

/// A read of the series held.
async fn series<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    asked(
        serving.ctx(),
        arrived,
        &headers,
        query.as_deref(),
        Asking::Series,
        Vec::new(),
    )
    .await
}

async fn asked(
    ctx: &Ctx,
    arrived: Option<Extension<Arrived>>,
    headers: &HeaderMap,
    query: Option<&str>,
    asking: Asking,
    label: Vec<u8>,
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
            limit: first("limit"),
            matches: pairs
                .iter()
                .filter(|(key, _)| key == MATCH)
                .map(|(_, value)| value.clone())
                .collect(),
            label,
        },
    };
    match dispatch(Command::Surface(Surfacing::Query(Box::new(asked))), ctx)
        .await
        .and_then(Outcome::queried)
    {
        Ok(queried) => (
            StatusCode::from_u16(queried.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            [(header::CONTENT_TYPE, queried.octets.media_type)],
            queried.octets.bytes,
        )
            .into_response(),
        Err(problem) => went_wrong(&problem),
    }
}

#[cfg(test)]
mod tests;
