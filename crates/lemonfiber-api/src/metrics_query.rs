//! Where a renderer reads the metrics store, as Prometheus' HTTP API answers a datasource.
//!
//! **Open without a session, and taken only with a key.** The renderer holds no session and
//! no key to this surface: it holds the one key the core minted for it when it provisioned
//! it, and presents that as its bearer token. Its datasource is pointed at [`QUERY`] and asks
//! the instant and range queries, and the reads of the labels and series held, beneath it,
//! which answer nothing else.
//!
//! **Asked either way Prometheus is.** A renderer asks with its parameters in the address, or
//! posts them as a form where Prometheus takes one; [`Told`] reads both the same way.

use axum::extract::{FromRequest, Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use lemonfiber_core::app::admitting::Arrived;
use lemonfiber_core::app::{dispatch, Command, Outcome, Surfacing};
use lemonfiber_core::metrics_query::{Asked, Asking, Parameters};

use crate::notify_events::BEARER;
use crate::read::went_wrong;
use crate::refusal::Refusal;
use crate::router::Serving;
use crate::routing::{Serves, Taking};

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
const LARGEST: usize = 64 * 1024;

/// The parameter each series selector a read is narrowed to is given as.
const MATCH: &str = "match[]";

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
    NAMED.contains(&path) || named(path).is_some_and(|name| !name.is_empty() && !name.contains('/'))
}

/// Whether `path` is one of the doors a renderer reads the metrics store at by posting a form.
#[must_use]
pub fn takes_a_form(path: &str) -> bool {
    NAMED.contains(&path)
}

/// The label's name in a path of [`LABEL_VALUES`], as it was sent.
fn named(path: &str) -> Option<&str> {
    path.strip_prefix(BEFORE_NAME)
        .and_then(|rest| rest.strip_suffix(AFTER_NAME))
}

/// The routes, each answering with Prometheus' JSON.
#[must_use]
pub fn routes() -> Serves<Serving> {
    Serves::new()
        .get(INSTANT, instant, &[])
        .get(RANGE, range, &[])
        .get(LABELS, labels, &[])
        .get(LABEL_VALUES, label_values, &[])
        .get(SERIES, series, &[])
        .post(INSTANT, instant, Taking::Form, &[])
        .post(RANGE, range, Taking::Form, &[])
        .post(LABELS, labels, Taking::Form, &[])
        .post(SERIES, series, Taking::Form, &[])
}

/// An instant query.
async fn instant(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    told: Told,
) -> Response {
    asked(
        &serving,
        arrived,
        &headers,
        &told,
        Asking::Instant,
        Vec::new(),
    )
    .await
}

/// A range query.
async fn range(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    told: Told,
) -> Response {
    asked(
        &serving,
        arrived,
        &headers,
        &told,
        Asking::Range,
        Vec::new(),
    )
    .await
}

/// A read of the label names held.
async fn labels(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    told: Told,
) -> Response {
    asked(
        &serving,
        arrived,
        &headers,
        &told,
        Asking::Labels,
        Vec::new(),
    )
    .await
}

/// A read of one label's values, the label named by the path as the bytes it was sent as.
async fn label_values(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    uri: Uri,
    told: Told,
) -> Response {
    let label = named(uri.path())
        .map(|name| percent_encoding::percent_decode_str(name).collect())
        .unwrap_or_default();
    asked(
        &serving,
        arrived,
        &headers,
        &told,
        Asking::LabelValues,
        label,
    )
    .await
}

/// A read of the series held.
async fn series(
    State(serving): State<Serving>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    told: Told,
) -> Response {
    asked(
        &serving,
        arrived,
        &headers,
        &told,
        Asking::Series,
        Vec::new(),
    )
    .await
}

/// What a renderer asks with, a form's parameters ahead of the address's, the first given for
/// a name being the one Prometheus takes.
struct Told(Vec<(String, String)>);

impl Told {
    /// The parameters each of `forms` writes, in their order.
    fn read(forms: &[&[u8]]) -> Self {
        Self(
            forms
                .iter()
                .flat_map(|form| form_urlencoded::parse(form).into_owned())
                .collect(),
        )
    }

    /// Every value given for `name`.
    fn given<'a>(&'a self, name: &'a str) -> impl Iterator<Item = String> + 'a {
        self.0
            .iter()
            .filter(move |(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }

    /// The first value given for `name`.
    fn first(&self, name: &str) -> Option<String> {
        self.given(name).next()
    }
}

impl FromRequest<Serving> for Told {
    type Rejection = StatusCode;

    async fn from_request(request: Request, _: &Serving) -> Result<Self, Self::Rejection> {
        let (parts, body) = request.into_parts();
        let address = parts.uri.query().unwrap_or_default().as_bytes();
        if parts.method != Method::POST {
            return Ok(Self::read(&[address]));
        }
        if !posts_a_form(&parts.headers) {
            return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
        }
        let form = axum::body::to_bytes(body, LARGEST)
            .await
            .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
        Ok(Self::read(&[&form, address]))
    }
}

/// Whether `headers` say the body is a form.
fn posts_a_form(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case(FORM))
}

async fn asked(
    serving: &Serving,
    arrived: Option<Extension<Arrived>>,
    headers: &HeaderMap,
    told: &Told,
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
    let asked = Asked {
        presented: presented.to_owned(),
        from: Some(arrived.from),
        asking,
        parameters: Parameters {
            query: told.first("query"),
            time: told.first("time"),
            start: told.first("start"),
            end: told.first("end"),
            step: told.first("step"),
            limit: told.first("limit"),
            matches: told.given(MATCH).collect(),
            label,
        },
    };
    match dispatch(
        Command::Surface(Surfacing::Query(Box::new(asked))),
        &serving.ctx,
    )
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
