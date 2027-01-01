//! Where a renderer reads the metrics store, as Prometheus' HTTP API answers a datasource.
//!
//! **Open without a session, and taken only with a key.** The renderer holds no session and
//! no key to this surface: it holds the one key the core minted for it when it provisioned
//! it, and presents that as its bearer token. Its datasource is pointed at [`QUERY`] and asks
//! the instant and range queries, and the reads of the labels and series held, beneath it,
//! which answer nothing else.
//!
//! **Asked either way Prometheus is.** A renderer asks with its parameters in the address, or
//! posts them as a form where Prometheus takes one, and both are handed on as they came.

use axum::Extension;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use lemonfiber_core::app::admitting::Arrived;
use lemonfiber_core::app::{Command, Ctx, Outcome, Surfacing, dispatch};
use lemonfiber_core::metrics_query::Asked;
use lunarlight_promql::Endpoint;

use crate::notify_events::BEARER;
use crate::read::went_wrong;
use crate::refusal::Refusal;
use crate::routing::{Commanding, Serves, Taking};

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

/// The type a form is posted as.
const FORM: &str = "application/x-www-form-urlencoded";

/// The most bytes of a form that are read.
pub(crate) const LARGEST: usize = 64 * 1024;

/// What the path of [`LABEL_VALUES`] holds before the label's name.
const BEFORE_NAME: &str = "/api/metrics/query/api/v1/label/";

/// What the path of [`LABEL_VALUES`] holds after the label's name.
const AFTER_NAME: &str = "/values";

/// The paths [`LABEL_VALUES`] does not name a label in, each taking a form as well.
const NAMED: [&str; 4] = [INSTANT, RANGE, LABELS, SERIES];

/// Whether `path` is one of the doors a renderer reads the metrics store at: one of the
/// routes below, with a label's name, of one segment, where [`LABEL_VALUES`] takes one.
#[must_use]
pub fn reads_the_store(path: &str) -> bool {
    NAMED.contains(&path)
        || path
            .strip_prefix(BEFORE_NAME)
            .and_then(|rest| rest.strip_suffix(AFTER_NAME))
            .is_some_and(|name| !name.is_empty() && !name.contains('/'))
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
        .post(INSTANT, instant::<S>, Taking::Form, &[])
        .post(RANGE, range::<S>, Taking::Form, &[])
        .post(LABELS, labels::<S>, Taking::Form, &[])
        .post(SERIES, series::<S>, Taking::Form, &[])
}

/// An instant query.
async fn instant<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    request: Request,
) -> Response {
    asked(serving.ctx(), arrived, request, Endpoint::Query).await
}

/// A range query.
async fn range<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    request: Request,
) -> Response {
    asked(serving.ctx(), arrived, request, Endpoint::QueryRange).await
}

/// A read of the label names held.
async fn labels<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    request: Request,
) -> Response {
    asked(serving.ctx(), arrived, request, Endpoint::Labels).await
}

/// A read of one label's values, the label named by the path; a name that is no UTF-8 is
/// refused.
async fn label_values<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    Path(name): Path<String>,
    request: Request,
) -> Response {
    asked(serving.ctx(), arrived, request, Endpoint::LabelValues(name)).await
}

/// A read of the series held.
async fn series<S: Commanding>(
    State(serving): State<S>,
    arrived: Option<Extension<Arrived>>,
    request: Request,
) -> Response {
    asked(serving.ctx(), arrived, request, Endpoint::Series).await
}

/// The form `request` posts, empty where it is no `POST`.
///
/// # Errors
///
/// The status a body that is no form, or longer than [`LARGEST`], is refused with.
async fn form(request: Request) -> Result<Vec<u8>, StatusCode> {
    if request.method() != Method::POST {
        return Ok(Vec::new());
    }
    if !posts_a_form(request.headers()) {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    axum::body::to_bytes(request.into_body(), LARGEST)
        .await
        .map(|form| form.to_vec())
        .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)
}

/// Whether `headers` say the body is a form.
fn posts_a_form(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case(FORM))
}

/// What `endpoint` answers `request`, where it came over a connection that may carry a key and
/// presents the renderer's.
async fn asked(
    ctx: &Ctx,
    arrived: Option<Extension<Arrived>>,
    request: Request,
    endpoint: Endpoint,
) -> Response {
    let Some(Extension(arrived)) = arrived.filter(|Extension(arrived)| arrived.may_carry_a_key())
    else {
        return Refusal::KeyInTheClear.answered();
    };
    let presented = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix(BEARER))
        .unwrap_or_default()
        .to_owned();
    let query = request.uri().query().unwrap_or_default().to_owned();
    let form = match form(request).await {
        Ok(form) => form,
        Err(status) => return status.into_response(),
    };
    let asked = Asked {
        presented,
        from: Some(arrived.from),
        endpoint,
        query,
        form,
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
